//! Run saved PowerShell scripts in a private console. Only a local run
//! gets a prompt reader. Both local and remote output is decoded as UTF-8.

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// This app's own program, which needs no shell: it finds what one would.
#[cfg(windows)]
pub(super) fn app(program: &std::path::Path, asks: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(program);
    c.arg(asks).creation_flags(CREATE_NO_WINDOW);
    c
}

#[cfg(windows)]
pub(super) fn shell(env: &[(String, String)], local: bool) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    // Set the console code page, since changing only Console.Out misses
    // stderr and the output of native programs such as cmd.exe.
    let mut setup = variables(env);
    setup.push_str("[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)\n");
    if local {
        setup.push_str(PROMPTS);
    }
    setup.push_str(SCRIPT);
    let mut c = std::process::Command::new("powershell");
    c.args(["-NoProfile", "-Command", &setup]);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

/// Runs the saved text and ends as its last command did: with a program's
/// own exit code, or with 1 where a command of PowerShell's failed, unless
/// that was told to keep quiet about it, as `rm -f` is.
///
/// The text is parsed on its own, so using and param still come first, and
/// is out of the environment before the script can start a program.
///
/// Running the text counts as a command that went well, whatever happened
/// in it. So a line at its own end keeps how its last command went, after
/// an empty one, as a backtick there joins the next line to its own. The
/// text is parsed without it first, or it could complete one that is cut
/// off, such as `$x =`. It runs under a name, by which `Write-Error` then
/// calls it: without one PowerShell prints the whole text there.
///
/// PowerShell 5.1 also calls a program failed that ended with 0, once the
/// script redirects its errors and it wrote some. And an error doesn't say
/// that its command was to keep quiet, only where that stands: so it is
/// looked up there, and its parameters are read as PowerShell reads them.
///
/// `exit` would lose a table that waits for its last row.
#[cfg(windows)]
const SCRIPT: &str = r#"
$projectTransferPassed = $false
$projectTransferScript = [ScriptBlock]::Create($env:PROJECT_TRANSFER_SCRIPT)
if ($projectTransferScript) {
    try {
        $projectTransferScript = [ScriptBlock]::Create(
            $env:PROJECT_TRANSFER_SCRIPT + "`n`n" + '$projectTransferPassed = $?')
    } catch { $Error.Clear() }
    $env:PROJECT_TRANSFER_SCRIPT = $null
    $projectTransferPassed = $true
    ${function:This command} = $projectTransferScript
    . 'This command'
}
if (!$projectTransferPassed) {
    Set-StrictMode -Off
    $projectTransferError = $Error[0]
    if ($LASTEXITCODE) { $Host.SetShouldExit($LASTEXITCODE) }
    elseif ($projectTransferError -and
        "$($projectTransferError.FullyQualifiedErrorId)" -notlike 'NativeCommandError*') {
        $projectTransferAt = $projectTransferError.InvocationInfo
        $projectTransferCommand = if ($projectTransferScript) {
            $projectTransferScript.Ast.Find({ param($node)
                $node -is [Management.Automation.Language.CommandAst] -and
                $node.Extent.StartLineNumber -eq $projectTransferAt.ScriptLineNumber -and
                $node.Extent.StartColumnNumber -eq $projectTransferAt.OffsetInLine -and
                $node.Extent.StartScriptPosition.Line.Trim() -eq "$($projectTransferAt.Line)".Trim()
            }, $true)
        }
        $projectTransferQuiet = if ($projectTransferCommand) {
            [Management.Automation.Language.StaticParameterBinder]::BindCommand(
                $projectTransferCommand).BoundParameters['ErrorAction'].ConstantValue
        }
        if ("$projectTransferQuiet" -notin 'SilentlyContinue', 'Ignore', '0', '4') {
            $Host.SetShouldExit(1)
        }
    }
}
"#;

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
/// Only for what a script asks for, what is saved for it and where its
/// chain is: a shared secret can have any name, also one that PowerShell
/// itself goes by, as `$OFS` and `$WhatIfPreference` are.
fn variables(env: &[(String, String)]) -> String {
    // Names become code here, so only plain ones; inputs never have others.
    let plain = |v: &&String| v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    env.iter()
        .map(|(var, _)| var)
        .filter(|v| super::apps_own(v))
        .filter(plain)
        .map(|var| format!("${var} = $env:{var}\n"))
        .collect()
}

#[test]
fn powershell_gets_inputs_as_plain_variables_too() {
    for var in ["INPUT_A", "CONFIG_A", "CHAIN_FOLDER"] {
        let env = [(var.to_string(), "x".to_string())];
        assert_eq!(variables(&env), format!("${var} = $env:{var}\n"));
    }
    assert!(variables(&[]).is_empty());
    let odd = [("INPUT_A; Remove-Item x".to_string(), "x".to_string())];
    assert!(variables(&odd).is_empty());
    let secret = [("OFS".to_string(), "x".to_string())];
    assert!(variables(&secret).is_empty());
}
