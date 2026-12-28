import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const adrDir = join(process.cwd(), 'docs', 'adr')
const indexPath = join(adrDir, 'README.md')
const indexText = readFileSync(indexPath, 'utf8')

const validStatus = /^(Proposed|Accepted|Deprecated|Superseded by ADR-\d{4})$/
const requiredHeadings = [
  '## Context',
  '## Decision',
  '## Consequences',
  '## Revisit when',
]

const files = readdirSync(adrDir)
  .filter((name) => /^\d{4}-.+\.md$/.test(name))
  .sort()

const errors = []

for (const file of files) {
  const id = file.slice(0, 4)
  const text = readFileSync(join(adrDir, file), 'utf8')

  if (!indexText.includes(`./${file}`)) {
    errors.push(`${file}: missing from docs/adr/README.md index`)
  }

  const statusMatch = text.match(/^- \*\*Status:\*\*\s*(.+)$/m)
  if (!statusMatch) {
    errors.push(`${file}: missing "- **Status:** ..." metadata line`)
  } else if (!validStatus.test(statusMatch[1].trim())) {
    errors.push(`${file}: invalid status "${statusMatch[1].trim()}"`)
  }

  for (const heading of requiredHeadings) {
    if (!text.includes(heading)) {
      errors.push(`${file}: missing section "${heading}"`)
    }
  }

  const titlePrefix = `# ADR-${id}:`
  if (!text.startsWith(titlePrefix)) {
    errors.push(`${file}: must start with "${titlePrefix}"`)
  }
}

const indexedLinks = [...indexText.matchAll(/\(\.\/(\d{4}-[^)]+\.md)\)/g)].map(
  (m) => m[1],
)
for (const linked of indexedLinks) {
  if (!files.includes(linked)) {
    errors.push(`docs/adr/README.md: broken link to ./${linked}`)
  }
}

if (errors.length > 0) {
  for (const err of errors) console.error(`ADR check failed: ${err}`)
  process.exit(1)
}

console.log(`ADR check passed: ${files.length} ADRs indexed and valid.`)
