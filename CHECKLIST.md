# Open work – fs-module-catalog

- [ ] gate: parse every module forms.json with the starter reader before tagging (C4/fs-tool-release)
- [ ] first contact is written explicitly at source.add; a missing marker/record/file reads as Memory::Unreadable (never first contact); kit row plus a hostile test: delete the store, serve an older signed file -> refused (security, before V1) (15.12.2026). The seeded reference source is marked `never-read` explicitly (object `fs:CatalogReading`, written by `restore` into a store nothing was written to): that mark is the only missing floor that may be a first contact, or the first read is refused after this fix. Still open: a wiped store is seeded again, and a store that had data before the mark existed has none (16.12.2026)
- [ ] fs-texts-pack (dev-dependency of fs-catalog-service, test-only) is a git dependency on fs-tool-release rev d4eb70c6, which no tag contains: serve it in the registry or pin a tag and drop the rev (15.12.2026)
- [ ] before the first-contact fix uses the `never-read` mark as the licence for a first contact: the reseed of a wiped store must not hand out a new one (tie the seed to the install, or keep the hostile test red) (security, before V1) (16.12.2026)
- [ ] the notice kinds are made with status 503 (`NamedKind::fixed`) on a page that answers 200: check that no host reads the notice kind's status as an error (16.12.2026)
- [ ] the catalog service downcasts an entry to `Offer` to get its package reference: let the entry tell it itself (a default method `package()` on `Entry` in fs-kernel-catalogs, then use it here) (16.12.2026)
- [ ] the entry page of a component is "not found" since components are left out of the lists: keep it reachable by id, or let the dependency view link to the offer; decide before a window shows dependencies (16.12.2026)
- [x] the fallback detail "no catalog is read yet" (no enabled source) is a bare English string: make it a text name like the other cases (16.12.2026) - done 16.12.2026 (`catalog.notice.no-source`)
- [x] automatic read: the first one is one interval after the answer; decide whether a source never read is read at once when the person turns it on (16.12.2026) - decided 16.12.2026: it stays one interval after the answer
- [ ] automatic read: a failed read is said on the source and in `next`, a list that still shows entries has no notice of its own; a window that wants one needs it in the page contract (16.12.2026)
- [ ] `source.refresh` without a record returns only a count when some sources failed: a window sees which ones only by reading the source rows; say it in the help (review A1) (16.12.2026)
- [ ] first-contact hostile test, automatic-read variant: wipe the store, schedule due, serve an older signed file -> refused (security, before V1) (review B2) (16.12.2026)
- [ ] automatic read, clock set back: `since` is the time of the last read, so after a clock that was wrong forward is corrected `next` lies far ahead and nothing is read until then; cap `since` at now, or `next` at now + interval (review B3) (16.12.2026)
- [ ] `Schedule` and `ReadBy` are matched in several places: make them State objects (a `Choice` trait) at the next touch, §7a.2 (review B4) (16.12.2026)
- [ ] test that a person who is not the owner is refused on `schedule.set` (this command switches the network on) (review B5) (16.12.2026)
