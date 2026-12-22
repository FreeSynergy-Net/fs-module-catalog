# TODO fs-module-catalog

- [ ] PK-6 rest: one-time import of the old `sources.toml`/`serials.toml` (the user file, not the shipped data) into the records (floors included; old reference address rewritten and said, INST-REFURL)
- [ ] PK-6 rest: run the conformance kit `fs_module::run_conformance` over the service (needs a fixture)
- [ ] PK-6 rest: accepted entries are kept in memory only; after a restart `rows` of entries is empty until `source.refresh`
- [ ] PK-6 rest: `commands.json` is written by hand; make `commands.toml` + `fs-blueprint commands`, add `catalog/`, texts (`catalog.*` keys) and the source list in `forms.json`
- [ ] PK-6 rest: pins and `Cargo.lock` for the module kit once fs-kernel-rpc (rights, service-shell, service-kit) and the person client are published; CI is red until then
- [ ] a clone left behind after its deadline keeps its thread until the transport gives up; the limits are not yet a setting
- [ ] SECURITY, MUST before the release that switches from `FileSerials` to the service: import the old floors per `AddressKey`, keep the higher one, never lower (review K1)
- [ ] details of an entry (`single-record`) show title, summary, version only (AppStream component, risk R-3)
