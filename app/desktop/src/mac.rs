//! Small pieces of macOS that have no Tauri counterpart.

use std::ffi::{c_char, c_void};

use objc2::rc::Retained;
use objc2::AnyThread;
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use pip_core::{Error, Settings, StandupColor, SyncConfig, Vault};
use security_framework::passwords::{delete_generic_password, get_generic_password, set_generic_password};

// MARK: Idle time

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> *mut c_void;
    fn IOServiceGetMatchingService(port: u32, matching: *mut c_void) -> u32;
    fn IORegistryEntryCreateCFProperty(entry: u32, key: *const c_void, allocator: *const c_void, options: u32) -> *mut c_void;
    fn IOObjectRelease(object: u32) -> i32;
}

/// Seconds since the last key press or mouse move.
pub fn idle_seconds() -> Option<i64> {
    let key = ns("HIDIdleTime");
    unsafe {
        let service = IOServiceGetMatchingService(0, IOServiceMatching(c"IOHIDSystem".as_ptr()));
        if service == 0 {
            return None;
        }
        let value = IORegistryEntryCreateCFProperty(service, Retained::as_ptr(&key).cast(), std::ptr::null(), 0);
        IOObjectRelease(service);
        // CFNumber and NSNumber are the same object.
        let nanoseconds: Retained<NSNumber> = Retained::from_raw(value.cast())?;
        Some(nanoseconds.as_i64() / 1_000_000_000)
    }
}

// MARK: Drawing

/// Traditional Japanese colours, with the values from nipponcolors.com.
fn standup_color(color: StandupColor) -> u32 {
    match color {
        StandupColor::Green => 0x91AD70, // yanagizome
        StandupColor::Amber => 0xB17844, // biwacha
        StandupColor::Red => 0xA35E47,   // kakishibu
    }
}

const GINNEZUMI: u32 = 0x91989F;

/// The app icon's clappers: the left one shows the standup colour, the right one the category.
pub fn clappers(standup: StandupColor, category: Option<&str>) -> Retained<NSImage> {
    let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(17.0, 18.0));
    #[allow(deprecated)]
    image.lockFocus();
    fill_stick(4.8, 8.4, 12.0, &color(standup_color(standup), 1.0));
    let right = category.map_or_else(|| color(GINNEZUMI, 0.5), |c| color(hex(c).unwrap_or(GINNEZUMI), 1.0));
    fill_stick(12.2, 9.6, -9.0, &right);
    #[allow(deprecated)]
    image.unlockFocus();
    image
}

fn fill_stick(x: f64, y: f64, degrees: f64, fill: &NSColor) {
    let rect = NSRect::new(NSPoint::new(-2.0, -7.0), NSSize::new(4.0, 14.0));
    let stick = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, 0.6, 0.6);
    let transform = NSAffineTransform::transform();
    transform.translateXBy_yBy(x, y);
    transform.rotateByDegrees(degrees);
    stick.transformUsingAffineTransform(&transform);
    fill.setFill();
    stick.fill();
}

/// Reads #6C85B7.
fn hex(text: &str) -> Option<u32> {
    u32::from_str_radix(text.strip_prefix('#')?, 16).ok()
}

fn color(hex: u32, alpha: f64) -> Retained<NSColor> {
    let part = |shift: u32| f64::from(hex >> shift & 0xFF) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(part(16), part(8), part(0), alpha)
}

// MARK: What Pip remembers

/// The names Pip has always used, so settings carry over.
pub struct Defaults;

impl Defaults {
    pub const STANDUP_START: &str = "startTime";
    pub const STANDUP_INTERVAL: &str = "intervalSeconds";
    pub const IDLE_AFTER: &str = "idleThresholdSeconds";
    pub const BREAK_AFTER: &str = "breakThresholdSeconds";
    const OWN_TIMER: &str = "ownTimer";
    const LAST_ALIVE: &str = "lastAliveAt";
    const LAST_CATEGORY: &str = "lastCategory";

    pub fn seconds(key: &str, otherwise: i64) -> i64 {
        match store().integerForKey(&ns(key)) as i64 {
            stored if stored > 0 => stored,
            _ => otherwise,
        }
    }

    pub fn set_seconds(key: &str, seconds: i64) {
        store().setInteger_forKey(seconds as isize, &ns(key));
    }

    pub fn moment(key: &str) -> Option<i64> {
        let date = store().objectForKey(&ns(key))?.downcast::<NSDate>().ok()?;
        Some((date.timeIntervalSince1970() * 1000.0).round() as i64)
    }

    pub fn set_moment(key: &str, at: Option<i64>) {
        let date = at.map(|at| NSDate::dateWithTimeIntervalSince1970(at as f64 / 1000.0));
        unsafe { store().setObject_forKey(date.as_deref().map(|d| d.as_ref()), &ns(key)) };
    }

    fn text(key: &str) -> Option<String> {
        store().stringForKey(&ns(key)).map(|s| s.to_string())
    }

    fn set_text(key: &str, text: Option<&str>) {
        let text = text.map(ns);
        unsafe { store().setObject_forKey(text.as_deref().map(|t| t.as_ref()), &ns(key)) };
    }
}

impl Settings for Defaults {
    fn own_timer(&self) -> Option<String> {
        Self::text(Self::OWN_TIMER)
    }
    fn set_own_timer(&mut self, id: Option<&str>) {
        Self::set_text(Self::OWN_TIMER, id);
    }
    fn last_alive_at(&self) -> Option<i64> {
        Self::moment(Self::LAST_ALIVE)
    }
    fn set_last_alive_at(&mut self, at: Option<i64>) {
        Self::set_moment(Self::LAST_ALIVE, at);
    }
    fn last_category(&self) -> Option<String> {
        Self::text(Self::LAST_CATEGORY)
    }
    fn set_last_category(&mut self, id: &str) {
        Self::set_text(Self::LAST_CATEGORY, Some(id));
    }
}

fn store() -> Retained<NSUserDefaults> {
    NSUserDefaults::standardUserDefaults()
}

/// The sync address and token, in the login Keychain. Reading can wait for the user.
pub struct Keychain {
    pub service: String,
}

const ACCOUNT: &str = "sync";

impl Vault for Keychain {
    fn load(&self) -> Option<SyncConfig> {
        serde_json::from_slice(&get_generic_password(&self.service, ACCOUNT).ok()?).ok()
    }

    fn save(&self, config: &SyncConfig) -> pip_core::Result<()> {
        let json = serde_json::to_vec(config).map_err(|e| Error::Keychain(e.to_string()))?;
        set_generic_password(&self.service, ACCOUNT, &json).map_err(|e| Error::Keychain(e.to_string()))
    }

    fn remove(&self) {
        let _ = delete_generic_password(&self.service, ACCOUNT);
    }
}

// MARK: Helpers

pub fn ns(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}

pub fn launches_at_login() -> bool {
    unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
}

pub fn launch_at_login(on: bool) -> Result<(), String> {
    let service = unsafe { SMAppService::mainAppService() };
    let result = unsafe { if on { service.registerAndReturnError() } else { service.unregisterAndReturnError() } };
    result.map_err(|e| e.localizedDescription().to_string())
}

/// The page about this app, where the user chooses whether notifications stay.
pub fn open_notification_settings(id: &str) {
    let page = ns(&format!("x-apple.systempreferences:com.apple.Notifications-Settings.extension?id={id}"));
    if let Some(url) = NSURL::URLWithString(&page) {
        NSWorkspace::sharedWorkspace().openURL(&url);
    }
}

/// Another copy of this app would track, ask and sync the same timer.
pub fn already_running() -> bool {
    let Some(id) = NSBundle::mainBundle().bundleIdentifier() else { return false };
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&id).count() > 1
}
