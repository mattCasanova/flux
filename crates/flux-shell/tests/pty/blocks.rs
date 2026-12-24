// What a pane's terminal makes of a real zsh: every byte it wrote,
// handed to a terminal that was given its nonce.

use flux_blocks::{Block, CommandLine, End, HiddenBytes, Run};
use flux_color::Color;
use flux_palette::Palette;
use flux_terminal::{Prompt, Terminal, TerminalSetup};

use crate::running::{PLAIN, SIZE, Zsh, nonce};

fn text(bytes: &HiddenBytes) -> String {
    String::from_utf8_lossy(bytes.as_bytes()).into_owned()
}

fn lines(block: &Block<'_>) -> Vec<String> {
    block.lines().map(|line| line.text().to_owned()).collect()
}

fn numbered(to: u16) -> Vec<String> {
    (1..=to).map(|number| format!("row {number}")).collect()
}

#[test]
fn three_commands_are_three_blocks_each_with_what_it_printed_and_how_it_ended() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let typed = [
        "print hello",
        "print -n part; false",
        "for i in {1..100}; do print row $i; done",
    ];
    for line in typed {
        zsh.run(line);
    }
    let setup = TerminalSetup::new(Palette::new(Color::BLACK, Color::BLACK)).with_nonce(nonce());
    let mut terminal = Terminal::new(SIZE, setup);
    let _answers = terminal.feed(&zsh.bytes);
    assert_eq!(terminal.prompt(), Prompt::Open);

    let blocks: Vec<Block<'_>> = terminal.blocks().collect();
    let (between, ran): (Vec<&Block<'_>>, Vec<&Block<'_>>) =
        blocks.iter().partition(|block| block.command().is_none());
    let prompts: Vec<Vec<String>> = between.into_iter().map(lines).collect();
    assert_eq!(prompts, typed.map(|line| vec![format!("> {line}")]));

    let home = zsh.home().canonicalize().expect("the home is there");
    let mut codes: Vec<i32> = Vec::new();
    for (block, line) in ran.iter().zip(typed) {
        let command = block.command().expect("a command's");
        assert!(matches!(command.line(), CommandLine::Said(said) if text(said) == line));
        let folder = command.folder().map(text).expect("zsh says its folder");
        assert_eq!(
            std::path::Path::new(&folder).canonicalize().ok(),
            Some(home.clone())
        );
        let Run::Ended(End::Known { exit_code, ran_for }) = command.run() else {
            panic!("{line} has not ended as it should: {command:?}");
        };
        assert!(ran_for.is_some(), "zsh times {line}");
        codes.push(exit_code);
    }
    assert_eq!(codes, [0_i32, 1_i32, 0_i32]);
    let printed: Vec<Vec<String>> = ran.into_iter().map(lines).collect();
    assert_eq!(printed[0], ["hello"]);
    // zsh's own mark for a line with no end, and blanks to the edge.
    assert_eq!(printed[1].len(), 1);
    assert_eq!(printed[1][0].trim_end(), "part%");
    assert_eq!(printed[2], numbered(100), "more than a screen of them");
}
