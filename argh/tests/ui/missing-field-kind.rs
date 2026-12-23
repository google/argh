/// Command
#[derive(argh::ArgsInfo)]
struct Cmd {
    #[argh(greedy)]
    args: Vec<String>,
}

fn main() {}
