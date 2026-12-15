//! Run saved PowerShell scripts in a private console. Only a local run
//! gets a prompt reader. Both local and remote output is decoded as UTF-8.

#[cfg(windows)]
pub(super) fn shell(env: &[(String, String)], local: bool) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // Set the console code page, since changing only Console.Out misses
    // stderr and the output of native programs such as cmd.exe.
    let mut setup = variables(env);
    setup.push_str("[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)\n");
    if local {
        setup.push_str(PROMPTS);
    }
    // Parse the saved text on its own so using and param still come first.
    // Remove it from the environment before the script can spawn children.
    setup.push_str(
        r#"
$projectTransferScript = [ScriptBlock]::Create($env:PROJECT_TRANSFER_SCRIPT)
$env:PROJECT_TRANSFER_SCRIPT = $null
. $projectTransferScript
"#,
    );
    let mut c = std::process::Command::new("powershell");
    c.args(["-NoProfile", "-Command", &setup]);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

/// With redirected stdin, Windows PowerShell 5.1 swallows Read-Host's
/// prompt and echoes even a masked reply to stdout. Give the local session
/// a line reader that owns neither the window nor the console. The user's
/// script and all answers stay separate, including inside a called .ps1.
#[cfg(windows)]
const PROMPTS: &str = r#"
[Console]::SetIn([IO.StreamReader]::new([Console]::OpenStandardInput(), [Text.Encoding]::UTF8))
function Read-Host {
    [CmdletBinding()]
    param(
        [Parameter(Position=0, ValueFromRemainingArguments=$true)] [object[]] $Prompt,
        [switch] $AsSecureString,
        [switch] $MaskInput
    )
    if ($null -ne $Prompt) { [Console]::Write(($Prompt -join ' ') + ': ') }
    $answer = [Console]::ReadLine()
    [Console]::WriteLine()
    if ($null -eq $answer) { return }
    if (!$AsSecureString) { return $answer }
    $secret = [Security.SecureString]::new()
    foreach ($ch in $answer.ToCharArray()) { $secret.AppendChar($ch) }
    $secret.MakeReadOnly()
    return $secret
}
"#;

/// PowerShell reads an environment variable as `$env:INPUT_X`; a plain
/// variable of the same name lets `$INPUT_X` work there as it does in sh.
fn variables(env: &[(String, String)]) -> String {
    // Names become code here, so only plain ones; inputs never have others.
    let plain = |v: &&String| v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    env.iter()
        .map(|(var, _)| var)
        .filter(plain)
        .map(|var| format!("${var} = $env:{var}\n"))
        .collect()
}

#[test]
fn powershell_gets_inputs_as_plain_variables_too() {
    let env = [("INPUT_A".to_string(), "x".to_string())];
    assert_eq!(variables(&env), "$INPUT_A = $env:INPUT_A\n");
    assert!(variables(&[]).is_empty());
    let odd = [("A; Remove-Item x".to_string(), "x".to_string())];
    assert!(variables(&odd).is_empty());
}
