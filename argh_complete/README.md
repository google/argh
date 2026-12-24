# argh_complete

Generate Bash, Fish, Nushell, or Zsh completion scripts from the same command
definitions that [argh](https://docs.rs/argh/) uses to parse arguments.

## Try it in Bash

Create a binary named `greet` and add both crates.

```sh
cargo new greet
cd greet
cargo add argh argh_complete
```

Replace `src/main.rs` with the following code.

```rust
use argh::{ArgsInfo, FromArgs};
use argh_complete::{bash::Bash, Generator};

/// Print a greeting.
#[derive(FromArgs, ArgsInfo)]
struct Greet {
    /// print a Bash completion script and exit
    #[argh(switch)]
    completions: bool,

    /// name to greet
    #[argh(option)]
    name: Option<String>,
}

fn main() {
    let args: Greet = argh::from_env();
    if args.completions {
        print!("{}", Bash::generate("greet", &Greet::get_args_info()));
        return;
    }
    println!("Hello, {}!", args.name.as_deref().unwrap_or("world"));
}
```

Build the binary and load its completions into the current Bash session.

```bash
cargo build
export PATH="$PWD/target/debug:$PATH"
greet --completions > target/greet.bash
source target/greet.bash
```

Type `greet --na` and press Tab. Bash should complete the option to `--name`.
Run `greet --name Ada` to print `Hello, Ada!`.

## How it works

`FromArgs` parses the command line. `ArgsInfo` describes the command's flags,
options, and subcommands. The `Generator` trait turns that description into a
script. Pass the name users type in the shell as the first argument to
`generate`. After changing the command definition, rebuild and reload the script.

For other shells, use `fish::Fish`, `nushell::Nushell`, or `zsh::Zsh` in place
of `bash::Bash`. The [completion example](https://github.com/google/argh/blob/master/argh/examples/completion_example.rs)
shows how to select a shell with a subcommand.
