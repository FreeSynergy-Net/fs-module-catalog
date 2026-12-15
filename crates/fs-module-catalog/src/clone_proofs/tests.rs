//! Pattern: Test fixture – the proof files of one clone: the rules of the contract, links, folding names, the budget.

use fs_kernel_catalogs::conformance::run_proofs;

use super::*;

fn name(text: &str) -> FileName {
    FileName::parse(text).unwrap()
}

fn place() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.asc"), "1234").unwrap();
    std::fs::write(dir.path().join("b.asc"), "1234").unwrap();
    std::fs::write(dir.path().join("Upper.asc"), "1234").unwrap();
    std::fs::create_dir(dir.path().join("folder")).unwrap();
    dir
}

#[test]
fn the_rules_of_the_contract_hold() {
    let dir = place();
    let report = run_proofs(
        &CloneProofs::new(dir.path()),
        (&name("a.asc"), b"1234"),
        &name("absent"),
    );
    assert!(report.failures().is_empty(), "{:?}", report.failures());
    assert_eq!(report.checked(), 4);
}

#[test]
fn a_name_is_matched_as_written_and_only_a_file_is_answered() {
    let dir = place();
    let proofs = CloneProofs::new(dir.path());
    assert_eq!(proofs.proof(&name("upper.asc"), 10), Ok(None));
    assert!(matches!(
        proofs.proof(&name("folder"), 10),
        Err(ProofFault::Failed(_))
    ));
}

#[cfg(unix)]
#[test]
fn a_link_that_points_out_of_the_place_is_a_fault() {
    let dir = place();
    let outside = tempfile::NamedTempFile::new().unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("out.asc")).unwrap();
    std::os::unix::fs::symlink("/nowhere/at/all", dir.path().join("dead.asc")).unwrap();
    let proofs = CloneProofs::new(dir.path());
    for link in ["out.asc", "dead.asc"] {
        assert!(matches!(
            proofs.proof(&name(link), 10),
            Err(ProofFault::Failed(_))
        ));
    }
}

#[test]
fn the_budget_of_one_fetch_ends() {
    let dir = place();
    let few = CloneProofs::with_budget(dir.path(), 2, 100);
    assert!(few.proof(&name("a.asc"), 10).is_ok());
    assert!(few.proof(&name("a.asc"), 10).is_ok());
    assert_eq!(few.proof(&name("a.asc"), 10), Err(used_up()));
    let small = CloneProofs::with_budget(dir.path(), 10, 6);
    assert!(small.proof(&name("a.asc"), 10).is_ok());
    assert_eq!(small.proof(&name("b.asc"), 10), Err(used_up()));
    // what was read already is still answered
    assert_eq!(small.proof(&name("a.asc"), 10), Ok(Some(b"1234".to_vec())));
}
