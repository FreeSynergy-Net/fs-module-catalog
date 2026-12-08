# TODO fs-module-catalog

- [ ] PK-6 rest: one-time import of the old `sources.toml`/`serials.toml` into the records (floors included; old reference address rewritten and said, INST-REFURL)
- [ ] PK-6 rest: run the conformance kit `fs_module::run_conformance` over the service (needs a fixture)
- [ ] PK-6 rest: accepted entries are kept in memory only; after a restart `rows` of entries is empty until `source.refresh`
- [ ] PK-6 rest: `commands.json` is written by hand; make `commands.toml` + `fs-blueprint commands`, add `catalog/`, texts (`catalog.*` keys) and the source list in `forms.json`
- [ ] PK-6 rest: pins and `Cargo.lock` for the module kit once fs-kernel-rpc (rights, service-shell, service-kit) and the person client are published; CI is red until then
- [ ] SECURITY: a fetch has no time limit and no size limit of the clone; a hanging server also delays the end of the service
- [ ] details of an entry (`single-record`) show title, summary, version only (AppStream component, risk R-3)
