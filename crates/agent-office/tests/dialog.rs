//! The confirmation dialog's argv and the parsing of its result. Nothing
//! here runs `osascript`.

use agent_office::service::dialog::{
    DialogResult, MESSAGE, SCRIPT, TITLE, dialog_args, parse_dialog_output,
};

#[test]
fn dialog_script_is_constant_and_text_is_argv() {
    assert_eq!(
        SCRIPT,
        [
            "on run argv",
            "display dialog (item 1 of argv) with title (item 2 of argv) buttons \
             {\"Cancel\", \"Turn On\"} default button \"Cancel\" cancel button \"Cancel\" \
             giving up after 60",
            "end run",
        ]
    );
    assert_eq!(TITLE, "Agent Office");
    assert_eq!(
        MESSAGE,
        "Let agents reopen closed sessions to act on your answers, without you watching? \
         Runs never prompt and stop after 15 minutes."
    );

    let message = "hi\" & do shell script \"touch x";
    let title = "t\" & do shell script \"touch y";
    let args = dialog_args(message, title);
    assert_eq!(
        args,
        [
            "-e", SCRIPT[0], "-e", SCRIPT[1], "-e", SCRIPT[2], "--", message, title,
        ]
    );
    let dashes = args.iter().position(|a| a == "--").unwrap();
    for arg in &args[..dashes] {
        assert!(!arg.contains("do shell script"), "{arg}");
    }
}

#[test]
fn only_exact_turn_on_result_confirms() {
    use DialogResult::{Declined, TurnOn};
    let cases = [
        (true, "button returned:Turn On, gave up:false", TurnOn),
        (true, "button returned:Turn On, gave up:false\n", TurnOn),
        (true, "button returned:, gave up:true", Declined),
        (true, "button returned:Turn On, gave up:true", Declined),
        (true, "", Declined),
        (false, "button returned:Turn On, gave up:false", Declined),
        (true, "button returned:Turn On, gave up:false\n\n", Declined),
        (true, " button returned:Turn On, gave up:false", Declined),
        (true, "button returned:Cancel, gave up:false", Declined),
    ];
    for (exit_ok, stdout, want) in cases {
        assert_eq!(
            parse_dialog_output(exit_ok, stdout),
            want,
            "{exit_ok} {stdout:?}"
        );
    }
}
