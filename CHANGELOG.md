# Changelog

Version = tag (number scheme 0.N.x: appending = x, a break = N). No tag is set by the work branch.

## Unreleased

## 0.12.1

Working version, only lightly tested, may change. A fix: 0.12.0 did not start on the installed starter.

### English

- Fixed: 0.12.0 was still built on the old rpc family (fs-rpc 0.14) and beat on the old file name `catalog.beat`; the starter 0.15.8 waits for `catalog.sock.beat` from a module above 0.11.2, so the catalog was reported as down (`host-notice-data-unreachable module=catalog cause=heartbeat`) and no offers were read. Now the module is on the 0.9 contract family like the packages module: fs-rpc 0.17.0, fs-kernel-rights 0.16.0, fs-kernel-service-shell 0.16.1, fs-kernel-service-kit 0.16.0, fs-kernel-interfaces and fs-kernel-module 0.9.0, fs-kernel-catalogs 0.9.0, fs-kernel-signing 0.8.7, fs-kernel-types 0.2.6, fs-signing-openpgp 0.4.0, fs-catalog-appstream 0.5.0. The dependency fs-person-service is gone: `installation_source` comes from fs-kernel-service-shell. The commands are read with `ModuleCatalog::parse`; `catalog/commands.json` has `catalog_version` 1.0.0, the help of each command is a text name (`catalog.help.<command>`, en and de in `texts/`, repacked), the published kinds are declared as `software-offer` and `software-declared` with `"sees": {"published": true}`; data folders come from `PrivateDataDir`; tests use `fs_kernel_way::Caller::made_up`. A machine that took 0.12.0 gets the fix with a normal `dnf upgrade`. AI help: Written with AI help, Claude Sonnet 5.5.

## 0.12.0

Working version, only lightly tested, may change.

### English

- Changed (breaking, pre-V1 working version, only lightly tested, may change): moved to the 0.8 contract family: `fs-interfaces` is `fs-kernel-interfaces` 0.8.6, `fs-types` is `fs-kernel-types` 0.2.5, `fs-module` is `fs-kernel-module` 0.8.6, `fs-rpc` 0.14.4 with the kit crates at 0.14.4, `fs-objects` 0.5.1, `fs-person-service` 0.8.0, `fs-kernel-catalogs`/`registry`/`signing` 0.8.6, `fs-jscalendar` 0.2.1, `fs-components-*` 0.16.0, `fs-forms-bind` tag v0.21.0 (test: four new basic words listed). Rust paths follow the renames. `fs-signing-openpgp` 0.3.0 and `fs-catalog-appstream` 0.4.0 come from the registry; the lock holds fs-* entries only. AI-assisted by Claude Sonnet 5.5.

## 0.11.2

Working version, only lightly tested, may change. A fix: the packages module can read the list of offers again.

### English

- Fixed: the pages of the offer tree form and of the declared tree form now say the type they answer with (`Page::answered`: `SoftwareOffer` / `SoftwareDeclared`). A neighbour that names the type of the kind it reads (the packages module over its read link) refused every such page as `unknown-form` ("the answer is not of the type that was asked for"), so its Installed page showed no program installed outside the installer. Test: `a_neighbour_that_names_the_type_takes_the_answer_of_the_offer_page` (red before, green after).
- Tests only: every entry row (`rows`, `tiles`) names its `source`; a person-added source is never a reference source (only `data/default-repositories.toml` makes one: `source.add` always sets `reference` off, a stored record has no such key); a second `source.add` of the shipped id is refused.
- Additive; no version is raised by this branch. AI help: Written with AI help, Claude Sonnet 5.5.

## 0.11.1

### English

- Working version, only lightly tested, may change.
- The page of offers carries `source.refresh` in `may` (also with no record), so a window draws its read button when the list is empty.
- The default repositories file is `crates/fs-module-catalog/data/default-repositories.toml` (was `sources.toml`; rows `[[repository]]` with id, url, kind, `key`, enabled, reference). `key` names the trust object that must vouch (`openpgp-catalog`, `tuf`); a row without a known key, with a non-https address or a kind no delivery reads is refused. The file is compiled into the module (not user-writable); a file that does not read gives NO default repository and the page says so (text `catalog.repository.no-default`, en and de); there is no built-in address.
- A catalog read from a default repository is kept only when the pinned trust object vouched for it (the signature check itself is unchanged).
- Changed (behaviour): none for a person who already has the reference repository. `source.refresh` without `id` still reads every enabled source; a failing one is shown on its own record and does not hide the others. The command name `source.refresh` and the form `declared@1.0.0` of 0.11.0 are kept.
- Pins (`reading.rs`) are tested: vouched by the pinned object kept; vouched only by the other one, or not vouched, dropped. A row key that is empty, unknown or a third name refuses the whole file.
- Not fixed here: the dialog that asks for the optional `id` ("Kurzname") is drawn by the forms host (fs-kernel-forms); the pin is the trust object name, not the signer fingerprint (cards in CHECKLIST.md).
- AI help: Written with AI help, Claude Sonnet 5.5.

## 0.11.0

### English

- Working version, only lightly tested, may change.
- The default sources are data now: `crates/fs-module-catalog/data/sources.toml` (id, url, kind, enabled, reference), shipped inside the module and read like `listing.toml`. The first row is the reference source `freesynergy`; the compiled address constant is gone (the data is part of the binary, so there is no missing-file case). A row naming a kind other than `git`, a first row that is not the reference, or an unknown key refuses to load (a test holds the shipped file).
- Changed (breaking): the public constants `REFERENCE_ID` and `REFERENCE_URL` are removed; use the functions `reference_id()` and `reference_url()` (new `default_sources()` lists all rows). Only the retired fs-packages and fs-store used the constants. The next tag is 0.11.0 (the version is not raised by this branch).
- The reader of `sources.toml` refuses more than one reference row and an address the crate does not take (https only by default).
- No behaviour change for a person: the same single source, the same state of a new store.
- New read form `declared@1.0.0` (kind `SoftwareDeclared`, published): what a package CLAIMS to bring (its kinds with their fields and basic types) and to use of other modules, as a tree by `parent` out of the accepted catalogs (`src/declared.rs`); the scope is one package or empty for all. Which source answers is one rule now (`src/answering.rs`), shared with the offers. A package without a declaration, an unknown one, one of a source that is not accepted, and one with a value that cannot be said has NO row: a missing row means "not declared", never "no secrets". Additive; no version is raised by this branch.
- Pins: `fs-kernel-catalogs` 0.7.12 (the declared part of an offer), `fs-types` 0.1.15 (`BasicType::Secret`).
- AI help: Written with AI help, Claude Sonnet 5.5.

## 0.10.2

### English

- Working version, only lightly tested, may change.
- Fix: 0.10.0 made the list empty (the released starter and installer showed no sources and no entries, 0.10.1 too): `catalog/forms.json` wrote the field type `datetime`, the contract word is `date-time`, so the host refused the whole file (`host-notice-data-contract contract=catalog cause=basic`). Updating to 0.10.2 repairs it. A test now holds every type word of the shipped files against the basic types of the contract.
- No other behaviour change.
- Known limit (security, to be fixed before V1): a deleted memory (store row or serials file) is read as first contact, so an older signed catalog would be accepted as the new floor. This applies to automatic reads too, not only to reads by a person.
- AI help: Written with AI help, Claude Sonnet 5.5.

## 0.10.1

### English

- Working version, only lightly tested, may change.
- Release pipeline pin raised: signatures now name their purpose. No behaviour change.
- AI help: Written with AI help, Claude Sonnet 5.5.

## 0.10.0

### English

- Working version, only lightly tested, may change. Security: this adds network reads without a click.
- The module can read the sources by itself, every so many hours, days or months (the recurrence words of JSCalendar, RFC 8984, `fs-jscalendar`). Off until a person answered; only a person in person sets it (`schedule.set`, `schedule.off`; a bot or a run is refused). The choice is kept in the module's own store and is readable as the record `CatalogSchedule` (`rows`, scope `schedule`, and `single-record`); what the data offers and the smallest interval is in `data/schedule.toml`.
- A read by schedule is the same reading as `source.refresh` (built-in keys, trust demand, floor, only switched-on sources) and is written down as the module's, never the person's (field `reader` of a source). One that fails keeps what is listed; the source says why and `next` says when the next try is, one interval later. What was missed while the machine was off is one read after the start. The first read is one interval after the answer; reading now is `source.refresh`.
- Changed (behaviour): while the question is not answered, the empty entry list and the refusal of the offer form of a never read source carry `catalog.notice.undecided` instead of `catalog.notice.never-read`; the list of sources offers `schedule.set` and `schedule.off`.
- Known limits of the automatic read: a list that still shows entries has no notice of its own for a failed read (the source and `next` say it); after the clock was set back, `next` can lie far ahead and nothing is read until then.
- An interval so large that there is no next time is refused by `schedule.set`. A stored choice that cannot be read is shown as `unreadable` (not as off) and reads nothing until the person answers again.
- Known limit (security, to be fixed before V1): a deleted memory (store row or serials file) is read as first contact, so an older signed catalog would be accepted as the new floor. This now applies to automatic reads too, not only to reads by a person.
- Who must move: a window that wants to ask the question sends these two commands (the first start and the settings of the installer).
- AI help: Written with AI help, Claude Sonnet 5.5.

## 0.9.0

### English

- Working version, only lightly tested, may change.
- Known limit (security, to be fixed before V1), as in 0.7.0 and 0.8.0: a deleted memory (store row or serials file) is still read as first contact, so an older signed catalog would be accepted as the new floor.
- The entries are also served as `tiles@1.1.0` (name, summary, version and source; the same search, the same empty notice, parts stay unlisted). No picture and no state: the catalog holds no icon and does not know what is installed.
- Changed (behaviour): `source.refresh` no longer needs a source. Without one it reads every switched-on source (the same checks, still a person only) and is offered on the list of sources. A source that fails does not stop the others; the command is refused only when none could be read, or when none is switched on (`catalog.notice.no-source`, en and de).
- Changed (behaviour): the AppStream reader is `fs-catalog-appstream` 0.3.0. `<requires><id>` now reaches the offers; an entry with a requirement that cannot be carried (also a requirement on itself) is offered without files.
- Changed (behaviour): the refusal of the offer form when no source is switched on carries the text name `catalog.notice.no-source` instead of a fixed English sentence.
- Who must move: a module `packages` that refuses every offer with a requirement must be able to install requirements before a catalog that names them is published.
- AI help: Written with AI help, Claude Sonnet 5.5.

## 0.8.0

### English

- Working version, only lightly tested, may change.
- Known gap (security, fixed before V1), as in 0.7.0: a deleted memory (store row or serials file) is still read as first contact, so an older signed catalog would be accepted as the new floor.
- The module says whether a source was never read, the read failed (with the reason), or it was read and is really empty: each source record has the choices `reading` and `why`, and an empty entry or offer page carries a notice (kinds `never-read`, `read-failed`, `read-empty`, with the name of a text in en and de). A new store marks the reference source `never-read`. Nothing is fetched by itself; the offers of no read source are still refused with `not-ready`.
- Changed (behaviour): the refusal of the offer form while no source is read keeps its word (`not-ready`), its status is 409 instead of 503 (the door drops the detail from 500 up) and its detail is now the name of the text of the case (`catalog.notice.never-read` or `catalog.why.<why>`) instead of one fixed sentence.
- A store with a floor and no note says the catalog is not loaded, never that it was never read. Writing the read note never fails a read or replaces its refusal.
- The record of one entry (`single-record` of `CatalogEntry`) carries `package`, a reference of type `Package` with the offer's name, so a window can draw the install command on it.
- Changed (behaviour): entries of the kind `component` (parts another package needs) are no longer in the entry list or on an entry page; which kinds are left out is data (`data/listing.toml`). The offers still hold them.
- Who must move: nobody (a frontend may show the notice; the module `packages` reads only the word `not-ready`, unchanged).
- AI help: Written with AI help, Claude Sonnet 5.5.

## 0.7.0

### English

- Working version, only lightly tested, may change. Adopts the 0.7.0 contract line (a breaking step, so 0.2.3 becomes 0.7.0, the number of the line). Registry pins, no dev patch: fs-interfaces, fs-module, fs-rpc, fs-kernel-* (catalogs, registry, signing, rights, service-shell, service-kit) and fs-trusted-path 0.7.0, fs-person-service 0.7.0, fs-signing-openpgp 0.2.0, fs-catalog-appstream 0.2.0, test-only fs-components-mf2 and fs-components-words 0.8.1, all from the `freesynergy` registry (only the test-only packer fs-texts-pack stays a git pin: not served). rust-version 1.89 -> 1.95.
- Behaviour: what the module remembers of a source is now the contract's `Memory` (first contact or the last accepted file); the memory itself takes no expiry, so it asks the freshness rule with "never expires" (the expiry is judged when the file is read). The neighbour read of the offers now needs the reader `packages` to be listed by the door, as the data already said (`readers.toml`).
- Refusals are built with `Refusal::from_wire` (same words and statuses as before); a card is to move them to reasons (`Why`).
- Known gap (security, fixed before V1): a deleted memory (store row or serials file) is still read as first contact, so an older signed catalog would be accepted as the new floor.
- Who must move: nobody.
- AI help: Written with AI help, Claude Sonnet 5.5.

## 0.2.3

### English

- The catalog service stays up while it waits for its owner ("me"). It starts with `serve_late` (fs-kernel-service-shell 0.6.7) and the owner source of the module person (`installation_source`, fs-person-service 0.6.6) instead of ending after 30 s. Before "me" exists it refuses every write with `not-set-up-yet` (503) and answers empty pages with the notice `not-set-up-yet`; when "me" comes, new connections get the module's own door, no restart. Behaviour after "me" is as before. Pins: fs-rpc and fs-kernel-service-shell 0.6.7, fs-interfaces 0.6.17, fs-person-service 0.6.6. New test `waits_for_owner` runs the shell's rows NS1-NS11 (`late_rows`) against the real start.
- Who must move: nobody.
- AI help: Written with AI help (Claude Sonnet 5.5).

## 0.2.2

### English

- The catalog names its readers. fs-rpc 0.6.6 gives a neighbour module a read link only if the PUBLISHER lists it (`Guarded::readable_by`); a publisher that names nobody is read by nobody. The catalog now lists its readers as data (`crates/fs-catalog-service/data/readers.toml`, default: `packages`, the installer module that reads the offers) and sets the list after `publishes` (in 0.6.6 `publishes` starts a fresh list). The file refuses unknown keys. Pin: fs-rpc 0.6.6. New tests `readers`: a listed holder (`packages`) is read-linked, an unlisted holder (`group` and others) gets nothing, the default is exactly the list in the data.
- Who must move: fs-module-catalog (this change: it is a publisher and must name its readers) and fs-module-packages (the reader; it is listed here, and must take fs-rpc 0.6.6 together with this release). A publisher that does not name its readers silently loses every neighbour read after taking fs-rpc 0.6.6; nothing fails loudly, the neighbours just see nothing.
- AI help: written with Claude (Sonnet 5.5); the change was reviewed by AI (Opus advisor reviews) and tested by CI.

## 0.2.1

### English

- Fix: the fields `state` and `reference` of a source named the type word `flag`, which the host does not know; it refused the whole `forms.json` and showed the module as down (`host-notice-data-contract cause=basic`). The word is `bool`. New test `forms_words` checks every field type word against the known list.

## 0.2.0

### English

- 0.2.0 (the BREAK of the record ids, `source:` and `entry:`, see CO-4 below). `state` and `reference` of a source are yes/no values (`Flag`), not words; `state` is labelled "Switched on".
- Pins: contract state v0.6.10 from the registry (fs-interfaces, fs-kernel-registry, fs-signing, fs-catalogs, fs-formats), fs-person-service 0.5, fs-catalog-appstream 7bd711ef, fs-signing-openpgp b485fb2d. The CI caller is pinned to fs-tool-release 87cf0b01.
- The module brings its words (`texts/de.mf2`, `en.mf2`, packed into `data/texts/`): column heads, field labels and command names are no raw ids any more.
- The page of one entry shows summary, description, version and source; the page of one source shows address, state and whether it was shipped (`single-record` maps `item`, `summary`, `fields`). New field `description` on `CatalogEntry`.
- For a window (CO-6): sources have forms of their own type `CatalogSource` (`rows`, `single-record`); every source and the source list say which commands they offer (`may`; a hint, the door still enforces); `source.enable`, `source.remove`, `source.refresh` take the record or `id` (`one_of`).
- A command with a step acts once (`By::step_for`): a repeat is answered `repeated` and runs nothing, another request under the same step is refused (422). Before, every step was refused.
- The version column of an entry is the version of its newest release, not its change mark.
- SECURITY: an expired catalog is no longer offered by a running module (`Accepted::expires`); it counts as not read.
- Offers for an installer module (CO-4): kind `SoftwareOffer` (published), form `offer@1.0.0` from accepted catalogs only; the kept clone is read back at start. BREAK: the record ids of sources and entries now start with `source:` and `entry:`.

- A clone has limits (`CloneLimits`: 2 minutes, 64 MiB on the disk). `source.refresh` refuses a switched-off source (422).
- New crate `fs-catalog-service` (PK-6): the module catalog on the module kit. Forms `rows` (scope `source` or `entry`, search `catalog.search`) and `single-record`; commands `source.add`, `source.enable`, `source.remove`, `source.refresh`, all for a person only; sources and rollback floors as ActivityStreams 2 objects; `build(start)` and `maker()`. Not yet: import of the old `sources.toml`/`serials.toml`.
- The rules of the source list are `SourceList` (used by `FileSources` too); `AddressKey` and `HeldFloor` hand a floor from another storage to a read.
- Contract: fs-kernel-interfaces 14ae29a3 (0.6.0), fs-signing-openpgp 4c42fc59. Pins only, no code change.
- Contracts pinned to fs-kernel-interfaces 1c94220f. The SHA-256 is `Digest::of` and the rule for serial, fork and expiry is `freshness` of the contracts; the module no longer exports a `freshness` of its own and does not depend on `sha2`.
- BREAK: a remembered serial without a hash (the old `serials.toml`) is no floor any more. The source counts as first contact, `Accepted::unhashed` names the serial, the record is replaced by the next accepted file. `SerialMemory::remembered` answers `Remembered { seen, unhashed }`.
- The signature of a catalog is judged at the time handed to `CatalogReader::read`, the same as its expiry.
- Written with the help of Claude (Anthropic).

### Deutsch

- 0.2.0 (der BRUCH der Datensatz-Kennungen, `source:` und `entry:`, siehe CO-4 unten). `state` und `reference` einer Quelle sind Ja/Nein-Werte (`Flag`), keine Wörter; `state` heißt jetzt „Eingeschaltet“.
- Pins: module kit und Tür 0.6.1, fs-person-service 0.5, fs-catalog-appstream 3851148e, fs-signing-openpgp 6c471383 (alle auf Vertrag c4c42e60, v0.6.1).
- Für ein Fenster (CO-6): Quellen haben Formen ihres eigenen Typs `CatalogSource` (`rows`, `single-record`); jede Quelle und die Liste sagen, welche Befehle sie anbieten (`may`; nur ein Hinweis, die Tür prüft weiter); `source.enable`, `source.remove`, `source.refresh` nehmen den Datensatz oder `id` (`one_of`).
- Ein Befehl mit step wirkt einmal (`By::step_for`): eine Wiederholung bekommt `repeated` und führt nichts aus, eine andere Anfrage unter demselben step wird abgelehnt (422). Vorher wurde jeder step abgelehnt.
- Die Versionsspalte eines Eintrags ist die Version seines neuesten release, nicht seine Änderungsmarke.
- SICHERHEIT: ein abgelaufener catalog wird von einem laufenden module nicht mehr angeboten (`Accepted::expires`); er gilt als nicht gelesen.
- Ein clone hat Grenzen (`CloneLimits`: 2 Minuten, 64 MiB auf der Platte). `source.refresh` lehnt eine ausgeschaltete Quelle ab (422).
- Neues crate `fs-catalog-service` (PK-6): das module catalog auf dem module kit. Formen `rows` (scope `source` oder `entry`, Suche `catalog.search`) und `single-record`; Befehle `source.add`, `source.enable`, `source.remove`, `source.refresh`, alle nur für eine Person; Quellen und Rollback-Grenzen als ActivityStreams-2-Objekte; `build(start)` und `maker()`. Noch nicht: Import der alten `sources.toml`/`serials.toml`.
- Die Regeln der Quellenliste sind `SourceList` (auch von `FileSources` benutzt); `AddressKey` und `HeldFloor` geben einem Lesevorgang die Grenze aus einer anderen Ablage.
- Vertrag: fs-kernel-interfaces 14ae29a3 (0.6.0), fs-signing-openpgp 4c42fc59. Nur die Pins, kein Code geaendert.
- Verträge fest auf fs-kernel-interfaces 1c94220f. Der SHA-256 ist `Digest::of` und die Regel für Seriennummer, Gabelung und Ablauf ist `freshness` der Verträge; das module exportiert kein eigenes `freshness` mehr und hängt nicht mehr an `sha2`.
- BRUCH: eine gemerkte Seriennummer ohne Hash (die alte `serials.toml`) ist keine Untergrenze mehr. Die Quelle gilt als Erstkontakt, `Accepted::unhashed` nennt die Nummer, der Eintrag wird durch die nächste angenommene Datei ersetzt. `SerialMemory::remembered` antwortet `Remembered { seen, unhashed }`.
- Die Signatur eines Katalogs wird zu dem Zeitpunkt beurteilt, den `CatalogReader::read` bekommt, wie sein Ablauf.
- Mit Hilfe von Claude (Anthropic) geschrieben.

## 0.1.0

### English

- The OpenPGP objects moved to the repository `fs-signing-openpgp` (the crate in this workspace is gone). With fs-lib-signature 0.2.0 an expired key or a revoked subkey is refused with the reason; a signature of another key is now `UnknownKey` instead of `Invalid`.
- Proofs are asked for by name (contract `Proofs`): a `Delivery` hands over the catalog file together with one object that answers for the files beside it; `GitDelivery` answers from the clone of that fetch, with a size limit per question and a budget per fetch; a link is a fault. `openpgp-catalog` asks for `<catalog>.asc`. The contract crates are pinned to a revision of fs-kernel-interfaces.
- Source addresses: only `https` unless the program allows more (`AddressPolicy`), checked when a source is added, when the list is loaded and right before the clone. Every spelling of one repository counts as one, for the list and for the memory of serials. A list with a forbidden or repeated entry is not loaded.
- `showable`: a screenshot is shown only with an `https` address, a SHA-256 and a licence; otherwise it is withheld with the reason (`Withheld`).
- Trust objects `openpgp-catalog` and `tuf`, and the crate `fs-signing-openpgp` with the verifier `openpgp-detached` (over fs-lib-signature). Everything fails closed. `tuf` refuses always, also with a root: it cannot check yet.
- First version: catalog sources and the memory of accepted serials (moved from fs-packages, the memory now also keeps the SHA-256 and reads the old `serials.toml`), the Git delivery of a source, and `CatalogReader`, the one flow that reads a signed catalog. It fails closed.
- Written with the help of Claude (Anthropic).

### Deutsch

- Die OpenPGP-Objekte sind in das Repository `fs-signing-openpgp` umgezogen (die crate in diesem Workspace ist weg). Mit fs-lib-signature 0.2.0 wird ein abgelaufener Schlüssel oder ein widerrufener Unterschlüssel mit Grund abgelehnt; eine Signatur eines anderen Schlüssels ist jetzt `UnknownKey` statt `Invalid`.
- Beweise werden beim Namen erfragt (Vertrag `Proofs`): eine `Delivery` übergibt die Katalogdatei zusammen mit einem Objekt, das für die Dateien daneben antwortet; `GitDelivery` antwortet aus dem Klon genau dieses Abrufs, mit Größengrenze je Frage und Budget je Abruf; ein Link ist ein Fehler. `openpgp-catalog` fragt nach `<katalog>.asc`. Die Vertrags-crates hängen an einer festen Revision von fs-kernel-interfaces.
- Quelladressen: nur `https`, solange das Programm nicht mehr erlaubt (`AddressPolicy`), geprüft beim Hinzufügen, beim Laden der Liste und direkt vor dem Klonen. Jede Schreibweise eines repository zählt als eine, für die Liste und für das Gedächtnis der Seriennummern. Eine Liste mit verbotenem oder doppeltem Eintrag wird nicht geladen.
- `showable`: ein screenshot wird nur mit `https`-Adresse, SHA-256 und Lizenz gezeigt; sonst wird er mit Grund zurückgehalten (`Withheld`).
- Vertrauensobjekte `openpgp-catalog` und `tuf` und die crate `fs-signing-openpgp` mit dem Verifier `openpgp-detached` (über fs-lib-signature). Im Zweifel nein. `tuf` lehnt immer ab, auch mit Wurzel: es kann noch nicht prüfen.
- Erste Fassung: Katalog-Quellen und das Gedächtnis der angenommenen Seriennummern (aus fs-packages verschoben, das Gedächtnis hält jetzt auch den SHA-256 und liest die alte `serials.toml`), die Git-Lieferung einer Quelle und `CatalogReader`, der eine Ablauf, der einen signierten Katalog liest. Im Zweifel nein.
- Geschrieben mit Hilfe von Claude (Anthropic).
