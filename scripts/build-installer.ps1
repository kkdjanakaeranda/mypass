<#
.SYNOPSIS
    Builds a single-file Windows Setup executable (`installer-dist\MyPass-Setup-1.0.0.exe`)
    with embedded coral shield icon, PE version metadata, and compressed payload.
#>
$ErrorActionPreference = "Stop"

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$version = "1.0.0"
$outDir = Join-Path $repoRoot "installer-dist"
$stageDir = Join-Path $outDir "_stage"

$guiExe = Join-Path $repoRoot "target\release\mypass-gui.exe"
$hostExe = Join-Path $repoRoot "target\release\mypass-host.exe"
$logoIco = Join-Path $repoRoot "crates\mypass-gui\assets\logo.ico"
$extDir = Join-Path $repoRoot "extensions\mypass-browser"

if (-not (Test-Path $guiExe) -or -not (Test-Path $hostExe)) {
    Write-Host "Building release binaries..." -ForegroundColor Yellow
    Push-Location $repoRoot
    cargo build --release --workspace
    Pop-Location
}

if (Test-Path $stageDir) { Remove-Item -Recurse -Force $stageDir }
New-Item -ItemType Directory -Force -Path $outDir, $stageDir | Out-Null

# 1. Stage payload (GUI exe, Native Host exe, icon, uninstaller, and Chrome/Edge extension)
$payloadRoot = Join-Path $stageDir "payload"
$payloadExt = Join-Path $payloadRoot "extensions\mypass-browser"
New-Item -ItemType Directory -Force -Path $payloadExt | Out-Null

Copy-Item $guiExe (Join-Path $payloadRoot "mypass-gui.exe")
Copy-Item $hostExe (Join-Path $payloadRoot "mypass-host.exe")
Copy-Item $logoIco (Join-Path $payloadRoot "logo.ico")
Copy-Item (Join-Path $extDir "*") $payloadExt -Recurse -Force

$uninstallScript = @'
Add-Type -AssemblyName System.Windows.Forms
$confirm = [System.Windows.Forms.MessageBox]::Show(
    "Uninstall MyPass v1.0.0?`n`nYour encrypted .mypass vault files in AppData will NOT be deleted.",
    "Uninstall MyPass",
    [System.Windows.Forms.MessageBoxButtons]::YesNo,
    [System.Windows.Forms.MessageBoxIcon]::Question
)
if ($confirm -ne [System.Windows.Forms.DialogResult]::Yes) { exit 0 }

Stop-Process -Name "mypass-gui" -ErrorAction SilentlyContinue
Stop-Process -Name "mypass-host" -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

$desktopLnk = Join-Path ([Environment]::GetFolderPath("Desktop")) "MyPass.lnk"
$startLnk = Join-Path ([Environment]::GetFolderPath("Programs")) "MyPass.lnk"
Remove-Item $desktopLnk, $startLnk -Force -ErrorAction SilentlyContinue
Remove-Item "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\MyPass" -Recurse -Force -ErrorAction SilentlyContinue

$installDir = Join-Path $env:LOCALAPPDATA "Programs\MyPass"
Start-Process cmd.exe -ArgumentList "/C timeout /t 1 /nobreak >nul & rmdir /S /Q `"$installDir`"" -WindowStyle Hidden
[System.Windows.Forms.MessageBox]::Show("MyPass has been uninstalled.", "MyPass", "OK", "Information") | Out-Null
'@
Set-Content -Path (Join-Path $payloadRoot "uninstall.ps1") -Value $uninstallScript -Encoding UTF8

$payloadZip = Join-Path $stageDir "payload.zip"
Compress-Archive -Path (Join-Path $payloadRoot "*") -DestinationPath $payloadZip -Force
Remove-Item -Recurse -Force $payloadRoot

# 2. Write self-contained C# Windows Forms setup stub
$setupCs = @'
using System;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("MyPass Setup")]
[assembly: AssemblyDescription("MyPass v1.0.0 — Local-First Desktop Password Wallet Installer")]
[assembly: AssemblyCompany("Janaka Eranda")]
[assembly: AssemblyProduct("MyPass")]
[assembly: AssemblyCopyright("Copyright (c) 2026 Janaka Eranda")]
[assembly: AssemblyVersion("1.0.0.0")]
[assembly: AssemblyFileVersion("1.0.0.0")]

static class Program
{
    const string AppName = "MyPass";
    const string Version = "1.0.0";
    const string Publisher = "Janaka Eranda";
    const string Homepage = "https://janakaeranda.konx.cc/";

    [STAThread]
    static void Main()
    {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);

        string installDir = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "Programs",
            "MyPass"
        );

        DialogResult confirm = MessageBox.Show(
            "Install MyPass v" + Version + " by " + Publisher + "?\n\n" +
            "Install location:\n" + installDir + "\n\n" +
            "Includes:\n" +
            "  • MyPass Desktop App (mypass-gui.exe)\n" +
            "  • Chrome / Edge Autofill Bridge (mypass-host.exe)\n" +
            "  • Browser Extension Folder\n" +
            "  • Desktop & Start Menu Shortcuts",
            "MyPass v" + Version + " Setup",
            MessageBoxButtons.YesNo,
            MessageBoxIcon.Information
        );

        if (confirm != DialogResult.Yes) return;

        try
        {
            KillRunning("mypass-gui");
            KillRunning("mypass-host");
            Thread.Sleep(250);

            Directory.CreateDirectory(installDir);
            ExtractEmbeddedZip("payload.zip", installDir);

            string targetExe = Path.Combine(installDir, "mypass-gui.exe");
            string iconPath = Path.Combine(installDir, "logo.ico");
            string uninstallPath = Path.Combine(installDir, "uninstall.ps1");

            CreateShortcut(
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "MyPass.lnk"),
                targetExe, installDir, iconPath
            );
            CreateShortcut(
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "MyPass.lnk"),
                targetExe, installDir, iconPath
            );

            RegisterUninstall(installDir, targetExe, uninstallPath);

            DialogResult launch = MessageBox.Show(
                "MyPass v" + Version + " was installed successfully!\n\nLaunch MyPass now?",
                "MyPass Setup Complete",
                MessageBoxButtons.YesNo,
                MessageBoxIcon.Information
            );

            if (launch == DialogResult.Yes)
            {
                Process.Start(new ProcessStartInfo(targetExe) { WorkingDirectory = installDir, UseShellExecute = true });
            }
        }
        catch (Exception ex)
        {
            MessageBox.Show(
                "Installation failed:\n" + ex.Message,
                "MyPass Setup Error",
                MessageBoxButtons.OK,
                MessageBoxIcon.Error
            );
        }
    }

    static void KillRunning(string name)
    {
        foreach (Process p in Process.GetProcessesByName(name))
        {
            try { p.Kill(); p.WaitForExit(1500); } catch { }
        }
    }

    static void ExtractEmbeddedZip(string resourceName, string destDir)
    {
        Assembly asm = Assembly.GetExecutingAssembly();
        using (Stream stream = asm.GetManifestResourceStream(resourceName))
        {
            if (stream == null) throw new InvalidOperationException("Embedded payload missing.");
            using (ZipArchive archive = new ZipArchive(stream, ZipArchiveMode.Read))
            {
                foreach (ZipArchiveEntry entry in archive.Entries)
                {
                    string outPath = Path.GetFullPath(Path.Combine(destDir, entry.FullName));
                    if (!outPath.StartsWith(Path.GetFullPath(destDir), StringComparison.OrdinalIgnoreCase))
                        continue;

                    if (string.IsNullOrEmpty(entry.Name))
                    {
                        Directory.CreateDirectory(outPath);
                    }
                    else
                    {
                        Directory.CreateDirectory(Path.GetDirectoryName(outPath));
                        entry.ExtractToFile(outPath, true);
                    }
                }
            }
        }
    }

    static void CreateShortcut(string shortcutPath, string targetPath, string workingDir, string iconPath)
    {
        Type shellType = Type.GetTypeFromProgID("WScript.Shell");
        object shell = Activator.CreateInstance(shellType);
        object shortcut = shellType.InvokeMember("CreateShortcut", BindingFlags.InvokeMethod, null, shell, new object[] { shortcutPath });
        Type scType = shortcut.GetType();
        scType.InvokeMember("TargetPath", BindingFlags.SetProperty, null, shortcut, new object[] { targetPath });
        scType.InvokeMember("WorkingDirectory", BindingFlags.SetProperty, null, shortcut, new object[] { workingDir });
        scType.InvokeMember("IconLocation", BindingFlags.SetProperty, null, shortcut, new object[] { iconPath });
        scType.InvokeMember("Description", BindingFlags.SetProperty, null, shortcut, new object[] { "MyPass — Local-First Desktop Password Wallet" });
        scType.InvokeMember("Save", BindingFlags.InvokeMethod, null, shortcut, null);
    }

    static void RegisterUninstall(string installDir, string targetExe, string uninstallPath)
    {
        using (RegistryKey key = Registry.CurrentUser.CreateSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\MyPass"))
        {
            if (key == null) return;
            key.SetValue("DisplayName", AppName + " " + Version);
            key.SetValue("DisplayVersion", Version);
            key.SetValue("Publisher", Publisher);
            key.SetValue("URLInfoAbout", Homepage);
            key.SetValue("DisplayIcon", targetExe);
            key.SetValue("InstallLocation", installDir);
            key.SetValue("UninstallString", "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"" + uninstallPath + "\"");
            key.SetValue("NoModify", 1, RegistryValueKind.DWord);
            key.SetValue("NoRepair", 1, RegistryValueKind.DWord);
        }
    }
}
'@

$csPath = Join-Path $stageDir "Setup.cs"
Set-Content -Path $csPath -Value $setupCs -Encoding UTF8

# 3. Compile single-file setup executable with embedded icon + payload.zip
$csc = "C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if (-not (Test-Path $csc)) {
    throw "Built-in .NET C# compiler not found at $csc"
}

$setupExe = Join-Path $outDir "MyPass-Setup-$version.exe"
if (Test-Path $setupExe) { Remove-Item -Force $setupExe }

& $csc /nologo /optimize+ /target:winexe `
    "/win32icon:$logoIco" `
    "/resource:$payloadZip,payload.zip" `
    "/out:$setupExe" `
    /r:System.Windows.Forms.dll `
    /r:System.IO.Compression.dll `
    /r:System.IO.Compression.FileSystem.dll `
    $csPath

if ($LASTEXITCODE -ne 0 -or -not (Test-Path $setupExe)) {
    throw "csc.exe failed with exit code $LASTEXITCODE"
}

Remove-Item -Recurse -Force $stageDir

Write-Host ""
Write-Host "Setup executable generated successfully!" -ForegroundColor Green
Get-Item $setupExe | Select-Object FullName, @{Name='SizeMB';Expression={[math]::Round($_.Length / 1MB, 2)}}
