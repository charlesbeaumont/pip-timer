use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{sel, DefinedClass, MainThreadOnly};
use objc2_app_kit::*;

use crate::mac::ns;
use crate::pip::Pip;

impl Pip {
    pub fn build_menu(&self) {
        let menu = &self.ivars().menu;
        menu.removeAllItems();
        self.add_actions(menu);
        self.add_separator(menu);
        self.add_categories(menu);
        self.add_separator(menu);
        self.add(menu, "Quit", "power", Some(sel!(quit:)), 0).setKeyEquivalent(&ns("q"));
    }

    fn add_actions(&self, menu: &NSMenu) {
        let tracker = self.ivars().tracker.borrow();
        if tracker.active().is_some() {
            self.add(menu, "Stop Tracker", "stop.fill", Some(sel!(stop:)), 0);
        } else if let Some(last) = tracker.last_category() {
            self.add(menu, &format!("Start Tracker ({})", last.name), "play.fill", Some(sel!(trackLast:)), 0);
        } else {
            self.add(menu, "Start Tracker", "play.fill", None, 0);
        }
        self.add(menu, "Reset Timer", "arrow.counterclockwise", Some(sel!(resetStandup:)), 0);
        self.add(menu, "Open Pip…", "macwindow", Some(sel!(openWindow:)), 0);
    }

    fn add_categories(&self, menu: &NSMenu) {
        let tracker = self.ivars().tracker.borrow();
        for (index, category) in tracker.categories().enumerate() {
            let item = self.add(menu, &category.name, &category.icon, Some(sel!(track:)), index as isize);
            check(&item, tracker.active().is_some_and(|e| e.category == category.id));
        }
    }

    fn add_separator(&self, menu: &NSMenu) {
        menu.addItem(&NSMenuItem::separatorItem(self.mtm()));
    }

    /// Without an action the item is greyed out by macOS.
    fn add(&self, menu: &NSMenu, title: &str, symbol: &str, action: Option<Sel>, tag: isize) -> Retained<NSMenuItem> {
        let item = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(self.mtm()), &ns(title), action, &ns("")) };
        unsafe { item.setTarget(Some(self)) };
        item.setTag(tag);
        if !symbol.is_empty() {
            item.setImage(NSImage::imageWithSystemSymbolName_accessibilityDescription(&ns(symbol), None).as_deref());
        }
        menu.addItem(&item);
        item
    }
}

fn check(item: &NSMenuItem, on: bool) {
    item.setState(if on { NSControlStateValueOn } else { NSControlStateValueOff });
}
