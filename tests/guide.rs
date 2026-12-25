#[path = "../examples/release/schema.rs"]
mod schema;

use schema::Release;

#[test]
fn the_readme_shows_the_actual_counterexample_for_a_new_route() {
    let guide = include_str!("../README.md").replace("\r\n", "\n");
    let source = guide
        .split_once("```graaf\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    let good = graaf::from_str_at::<Release>("release.graaf", source).unwrap();
    assert_eq!(good.outgoing(0).len(), 2);

    let bypass = source.replace("-> explain", "-> explain\n    explain -> publish");
    let error = graaf::from_str_at::<Release>("release.graaf", &bypass).unwrap_err();
    assert_eq!(&bypass[error.span()], "review.pass");
    assert_eq!(error.route().len(), 2);
    assert!(guide.contains(&error.to_string()), "{error}");
}
