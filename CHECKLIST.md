# Open work – fs-module-catalog

- [ ] gate: parse every module forms.json with the starter reader before tagging (C4/fs-tool-release)
- [ ] first contact is written explicitly at source.add; a missing marker/record/file reads as Memory::Unreadable (never first contact); kit row plus a hostile test: delete the store, serve an older signed file -> refused (security, before V1) (15.12.2026). The seeded reference source is marked `never-read` explicitly (object `fs:CatalogReading`, written by `restore` into a store nothing was written to): that mark is the only missing floor that may be a first contact, or the first read is refused after this fix. Still open: a wiped store is seeded again, and a store that had data before the mark existed has none (16.12.2026)
- [ ] fs-texts-pack (dev-dependency of fs-catalog-service, test-only) is a git dependency on fs-tool-release rev d4eb70c6, which no tag contains: serve it in the registry or pin a tag and drop the rev (15.12.2026)
