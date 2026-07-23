//! End-to-end checks for program-shaped session history.

use neume_dsl::parse;
use neume_history::session::SessionHistory;

#[test]
fn session_history_deduplicates_and_supports_dag_operations() {
    let directory = tempfile::tempdir().expect("tempdir");
    let mut session =
        SessionHistory::open(directory.path(), "performer").expect("open session history");

    let first = parse("section 'one' bars 1..2 voices all\n").expect("first program");
    let first_revision = session
        .commit_program(&first, "first")
        .expect("commit first");
    let duplicate = session
        .commit_program(&first, "same source")
        .expect("deduplicate first");
    assert_eq!(duplicate, first_revision);
    assert_eq!(session.history().revisions().unwrap().len(), 1);

    let second = parse("section 'one' bars 1..2 voices all\nsection 'two' bars 2..3 voices all\n")
        .expect("second program");
    let second_revision = session
        .commit_program(&second, "second")
        .expect("commit second");
    assert_eq!(session.blame_bar(2).unwrap(), second_revision);

    let third = parse(
        "section 'one' bars 1..2 voices all\nsection 'two' bars 2..3 voices all\nsection 'three' bars 3..4 voices all\n",
    )
    .expect("third program");
    let third_revision = session
        .commit_program(&third, "third")
        .expect("commit third");
    let regression = session
        .bisect_regression(first_revision, third_revision, |revision| {
            revision == second_revision || revision == third_revision
        })
        .expect("bisect");
    assert_eq!(regression, second_revision);

    session
        .branch_jam("same-take", third_revision)
        .expect("branch at tip");
    assert!(
        session
            .merge_take("same-take")
            .expect("merge tip")
            .is_clean()
    );
}
