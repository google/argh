use argh::FromArgs;

#[derive(FromArgs, PartialEq, Debug)]
/// Top-level command.
struct TopLevel {
    #[argh(subcommand)]
    nested: MySubCommandEnum,
}

#[derive(FromArgs, PartialEq, Debug)]
#[argh(subcommand)]
enum MySubCommandEnum {
    One(SubCommandOne),
    Two(SubCommandTwo),
}

#[derive(FromArgs, PartialEq, Debug)]
/// First subcommand.
#[argh(subcommand, name = "one", short = 'o')]
struct SubCommandOne {
    #[argh(switch)]
    /// fooey
    fooey: bool,
}

#[derive(FromArgs, PartialEq, Debug)]
/// Second subcommand.
#[argh(subcommand, name = "two")]
struct SubCommandTwo {
    #[argh(switch)]
    /// bar
    bar: bool,
}

#[test]
#[cfg(feature = "help")]
fn test_subcommand_short_help() {
    let early_exit = TopLevel::from_args(&["cmd"], &["help"]).unwrap_err();
    let output = early_exit.output;

    // Check that 'one' has its short name 'o'
    assert!(output.contains("one  o"), "Help output should contain 'one  o'");
    // Check that 'two' does NOT have a short name (it should just be 'two')
    assert!(output.contains("two "), "Help output should contain 'two '");
    assert!(!output.contains("two  t"), "Help output should NOT contain 'two  t'");

    let expected_part = "  one  o            First subcommand.
  two               Second subcommand.";
    assert!(
        output.contains(expected_part),
        "Help output did not match expected subcommand list formatting. Got:
{}",
        output
    );
}

#[test]
#[cfg(feature = "help")]
fn test_subcommand_short_help_own() {
    // Invoke via full name
    let early_exit_full = TopLevel::from_args(&["cmd"], &["one", "help"]).unwrap_err();
    assert!(
        early_exit_full.output.contains("Usage: cmd one [--fooey]"),
        "Usage should be 'cmd one ...'"
    );

    // Invoke via short name
    let early_exit_short = TopLevel::from_args(&["cmd"], &["o", "help"]).unwrap_err();
    assert!(
        early_exit_short.output.contains("Usage: cmd one [--fooey]"),
        "Usage should still be 'cmd one ...' even if 'o' was used"
    );

    assert_eq!(early_exit_full.output, early_exit_short.output);
}

#[test]
fn hidden_subcommand_is_still_callable() {
    #[derive(FromArgs, Debug)]
    /// Top-level command.
    struct Cmd {
        #[argh(subcommand)]
        nested: Commands,
    }

    #[derive(FromArgs, Debug, PartialEq)]
    #[argh(subcommand)]
    enum Commands {
        #[argh(hidden_help)]
        One(SubCommandOne),
        Two(SubCommandTwo),
    }

    let missing = Cmd::from_args(&["cmd"], &[]).unwrap_err().output;
    assert!(missing.contains("two"));
    assert!(!missing.contains("one"));
    for name in ["one", "o"] {
        let cmd = Cmd::from_args(&["cmd"], &[name, "--fooey"]).unwrap();
        assert_eq!(cmd.nested, Commands::One(SubCommandOne { fooey: true }));
        assert_eq!(Cmd::redact_arg_values(&["cmd"], &[name]).unwrap(), ["cmd", "one"]);
    }

    #[cfg(feature = "help")]
    {
        let help = Cmd::from_args(&["cmd"], &["--help"]).unwrap_err().output;
        assert!(help.contains("Second subcommand."));
        assert!(!help.contains("First subcommand."));
        let own = Cmd::from_args(&["cmd"], &["o", "--help"]).unwrap_err().output;
        assert!(own.contains("Usage: cmd one [--fooey]"));
    }
}

#[test]
#[cfg(feature = "help")]
fn all_subcommands_hidden() {
    #[derive(FromArgs, Debug)]
    /// Top-level command.
    struct Cmd {
        #[argh(subcommand)]
        _nested: Option<Commands>,
    }

    #[derive(FromArgs, Debug)]
    #[argh(usage = "custom usage")]
    /// Custom command.
    struct Custom {
        #[argh(subcommand)]
        _nested: Commands,
    }

    #[derive(FromArgs, Debug, PartialEq)]
    #[argh(subcommand)]
    enum Commands {
        #[argh(hidden_help)]
        One(SubCommandOne),
    }

    let help = Cmd::from_args(&["cmd"], &["--help"]).unwrap_err().output;
    assert!(help.starts_with("Usage: cmd\n"));
    assert!(!help.contains("Commands:"));
    let custom = Custom::from_args(&["cmd"], &["--help"]).unwrap_err().output;
    assert!(custom.starts_with("Usage: cmd custom usage\n"));
    assert!(!custom.contains("Commands:"));
    let missing = Custom::from_args(&["cmd"], &[]).unwrap_err();
    assert!(missing.output.contains("<command>"));
    assert!(!missing.output.contains("one"));
}
