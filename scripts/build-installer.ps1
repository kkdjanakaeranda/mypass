<#
.SYNOPSIS
    Builds a single-file 4-step Windows Setup Wizard (`installer-dist\MyPass-Setup-2.1.0.exe`)
    with Welcome -> Options/Folder -> Installing (Progress Bar) -> Finish screens.
#>
$ErrorActionPreference = "Stop"

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$version = "2.1.0"
$outDir = Join-Path $repoRoot "installer-dist"
$stageDir = Join-Path $outDir "_stage"

$guiExe = Join-Path $repoRoot "target\release\mypass-tauri.exe"
$hostExe = Join-Path $repoRoot "target\release\mypass-host.exe"
$logoIco = Join-Path $repoRoot "apps\mypass-desktop\src-tauri\icons\icon.ico"
$logoPng = Join-Path $repoRoot "apps\mypass-desktop\src-tauri\icons\icon.png"
$extDir = Join-Path $repoRoot "extensions\mypass-browser"
$distDir = Join-Path $repoRoot "apps\mypass-desktop\dist"

if (-not (Test-Path $distDir)) {
    Write-Host "Building Tauri v2 React frontend..." -ForegroundColor Yellow
    Push-Location (Join-Path $repoRoot "apps\mypass-desktop")
    npm.cmd ci
    npm.cmd run build
    Pop-Location
}

if (-not (Test-Path $guiExe) -or -not (Test-Path $hostExe)) {
    Write-Host "Building release binaries (mypass-tauri + mypass-host)..." -ForegroundColor Yellow
    Push-Location $repoRoot
    cargo build --release -p mypass-tauri -p mypass-host
    Pop-Location
}

if (Test-Path $stageDir) { Remove-Item -Recurse -Force $stageDir }
New-Item -ItemType Directory -Force -Path $outDir, $stageDir | Out-Null

# 1. Stage payload (GUI exe, Native Host exe, icon, uninstaller, and Chrome/Edge extension)
$payloadRoot = Join-Path $stageDir "payload"
$payloadExt = Join-Path $payloadRoot "extensions\mypass-browser"
New-Item -ItemType Directory -Force -Path $payloadExt | Out-Null

Copy-Item $guiExe (Join-Path $payloadRoot "MyPass.exe")
Copy-Item $hostExe (Join-Path $payloadRoot "mypass-host.exe")
Copy-Item $logoIco (Join-Path $payloadRoot "logo.ico")
Copy-Item (Join-Path $extDir "*") $payloadExt -Recurse -Force

$uninstallScript = @'
Add-Type -AssemblyName System.Windows.Forms
$confirm = [System.Windows.Forms.MessageBox]::Show(
    "Uninstall MyPass v2.1.0?`n`nYour encrypted .mypass vault files in AppData will NOT be deleted.",
    "Uninstall MyPass",
    [System.Windows.Forms.MessageBoxButtons]::YesNo,
    [System.Windows.Forms.MessageBoxIcon]::Question
)
if ($confirm -ne [System.Windows.Forms.DialogResult]::Yes) { exit 0 }

Stop-Process -Name "MyPass" -ErrorAction SilentlyContinue
Stop-Process -Name "mypass-tauri" -ErrorAction SilentlyContinue
Stop-Process -Name "mypass-gui" -ErrorAction SilentlyContinue
Stop-Process -Name "mypass-host" -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

$desktopLnk = Join-Path ([Environment]::GetFolderPath("Desktop")) "MyPass.lnk"
$startLnk = Join-Path ([Environment]::GetFolderPath("Programs")) "MyPass.lnk"
Remove-Item $desktopLnk, $startLnk -Force -ErrorAction SilentlyContinue
Remove-Item "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\MyPass" -Recurse -Force -ErrorAction SilentlyContinue

$installDir = $PSScriptRoot
Start-Process cmd.exe -ArgumentList "/C timeout /t 1 /nobreak >nul & rmdir /S /Q `"$installDir`"" -WindowStyle Hidden
[System.Windows.Forms.MessageBox]::Show("MyPass has been uninstalled.", "MyPass", "OK", "Information") | Out-Null
'@
Set-Content -Path (Join-Path $payloadRoot "uninstall.ps1") -Value $uninstallScript -Encoding UTF8

$payloadZip = Join-Path $stageDir "payload.zip"
Compress-Archive -Path (Join-Path $payloadRoot "*") -DestinationPath $payloadZip -Force
Remove-Item -Recurse -Force $payloadRoot

# 2. Write self-contained C# 4-step Windows Forms Setup Wizard
$setupCs = @'
using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("MyPass Setup")]
[assembly: AssemblyDescription("MyPass v2.1.0 — Local-First Desktop Password Wallet Installer")]
[assembly: AssemblyCompany("Janaka Eranda")]
[assembly: AssemblyProduct("MyPass")]
[assembly: AssemblyCopyright("Copyright (c) 2026 Janaka Eranda")]
[assembly: AssemblyVersion("2.1.0.0")]
[assembly: AssemblyFileVersion("2.1.0.0")]

static class Program
{
    [STAThread]
    static void Main()
    {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Application.Run(new SetupWizardForm());
    }
}

sealed class SetupWizardForm : Form
{
    const string AppName = "MyPass";
    const string Version = "2.1.0";
    const string Publisher = "Janaka Eranda";
    const string Website = "https://mypass.konx.cc/";

    static readonly Color Coral = Color.FromArgb(242, 92, 84);
    static readonly Color CoralDark = Color.FromArgb(224, 74, 66);
    static readonly Color Slate900 = Color.FromArgb(30, 41, 59);
    static readonly Color Slate500 = Color.FromArgb(100, 116, 139);
    static readonly Color SoftGray = Color.FromArgb(241, 245, 249);
    static readonly Color BorderGray = Color.FromArgb(226, 232, 240);

    int currentStep = 0;
    bool isInstalling = false;

    readonly Label[] stepLabels = new Label[4];
    readonly Panel contentPanel = new Panel();
    readonly Panel footerPanel = new Panel();
    readonly Button btnBack = new Button();
    readonly Button btnPrimary = new Button();
    readonly Button btnCancel = new Button();

    // Step 2 controls
    TextBox txtPath;
    CheckBox chkDesktop;
    CheckBox chkStartMenu;

    // Step 3 controls
    ProgressBar progressBar;
    Label lblProgressStatus;

    // Step 4 controls
    CheckBox chkLaunchNow;
    CheckBox chkSetupExtension;
    Label lblFinishSummary;

    readonly Panel[] pages = new Panel[4];

    public SetupWizardForm()
    {
        Text = "MyPass v" + Version + " Setup";
        ClientSize = new Size(580, 400);
        FormBorderStyle = FormBorderStyle.FixedDialog;
        MaximizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        BackColor = Color.White;
        Font = new Font("Segoe UI", 9.5f);

        try { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch { }

        BuildSidebar();
        BuildFooter();
        BuildPages();
        ShowStep(0);
    }

    void BuildSidebar()
    {
        Panel rail = new Panel
        {
            Dock = DockStyle.Left,
            Width = 180,
            BackColor = Coral,
            Padding = new Padding(20, 26, 16, 18)
        };

        PictureBox logoBox = new PictureBox
        {
            Size = new Size(58, 58),
            Location = new Point(22, 24),
            SizeMode = PictureBoxSizeMode.Zoom,
            BackColor = Color.Transparent
        };
        try
        {
            using (Stream s = Assembly.GetExecutingAssembly().GetManifestResourceStream("logo.png"))
            {
                if (s != null) logoBox.Image = Image.FromStream(s);
            }
        }
        catch { }

        Label brand = new Label
        {
            Text = "MyPass",
            ForeColor = Color.White,
            Font = new Font("Segoe UI", 16f, FontStyle.Bold),
            Location = new Point(20, 92),
            AutoSize = true
        };
        Label ver = new Label
        {
            Text = "Version " + Version,
            ForeColor = Color.FromArgb(254, 226, 226),
            Font = new Font("Segoe UI", 9f),
            Location = new Point(22, 122),
            AutoSize = true
        };

        string[] names = { "1.  Welcome", "2.  Install Options", "3.  Installing", "4.  Finish" };
        for (int i = 0; i < names.Length; i++)
        {
            stepLabels[i] = new Label
            {
                Text = names[i],
                Location = new Point(22, 168 + i * 30),
                Size = new Size(146, 24),
                ForeColor = Color.FromArgb(254, 202, 202),
                Font = new Font("Segoe UI", 9.5f)
            };
            rail.Controls.Add(stepLabels[i]);
        }

        Label credit = new Label
        {
            Text = "By " + Publisher + "\nmypass.konx.cc",
            ForeColor = Color.FromArgb(254, 226, 226),
            Font = new Font("Segoe UI", 8.2f),
            Location = new Point(22, 344),
            Size = new Size(146, 36)
        };

        rail.Controls.AddRange(new Control[] { logoBox, brand, ver, credit });
        Controls.Add(rail);
    }

    void BuildFooter()
    {
        footerPanel.Dock = DockStyle.Bottom;
        footerPanel.Height = 62;
        footerPanel.BackColor = SoftGray;
        footerPanel.Paint += (s, e) =>
        {
            using (Pen pen = new Pen(BorderGray))
                e.Graphics.DrawLine(pen, 0, 0, footerPanel.Width, 0);
        };

        StyleSecondaryButton(btnCancel, "Cancel");
        btnCancel.Location = new Point(20, 15);
        btnCancel.Click += (s, e) => { if (!isInstalling) Close(); };

        StyleSecondaryButton(btnBack, "< Back");
        btnBack.Location = new Point(206, 15);
        btnBack.Click += (s, e) => { if (currentStep == 1) ShowStep(0); };

        StylePrimaryButton(btnPrimary, "Next >");
        btnPrimary.Location = new Point(296, 15);
        btnPrimary.Click += OnPrimaryClick;

        footerPanel.Controls.AddRange(new Control[] { btnCancel, btnBack, btnPrimary });

        contentPanel.Dock = DockStyle.Fill;
        contentPanel.BackColor = Color.White;
        contentPanel.Padding = new Padding(26, 24, 26, 16);

        Panel rightHost = new Panel { Dock = DockStyle.Fill };
        rightHost.Controls.Add(contentPanel);
        rightHost.Controls.Add(footerPanel);
        Controls.Add(rightHost);
        rightHost.BringToFront();
    }

    void BuildPages()
    {
        // Page 0: Welcome
        Panel p0 = new Panel { Dock = DockStyle.Fill };
        p0.Controls.Add(MakeHeading("Welcome to MyPass Setup", 0));
        p0.Controls.Add(MakeBody(
            "This wizard will install MyPass v" + Version + " on your computer.\n\n" +
            "MyPass is a 100% offline, local-first password manager encrypted with Argon2id and XChaCha20-Poly1305.\n\n" +
            "What's included:\n" +
            "  •  MyPass Desktop Password Wallet\n" +
            "  •  Chrome / Edge / Brave Autofill Native Bridge\n" +
            "  •  Browser Extension Package\n" +
            "  •  Clean Windows Apps & Features Uninstaller",
            44, 240
        ));
        pages[0] = p0;

        // Page 1: Options & Install Folder
        Panel p1 = new Panel { Dock = DockStyle.Fill };
        p1.Controls.Add(MakeHeading("Choose Install Location", 0));
        p1.Controls.Add(MakeBody("Select where MyPass should be installed (no administrator privileges required).", 42, 40));

        Label lblFolder = new Label
        {
            Text = "DESTINATION FOLDER",
            Font = new Font("Segoe UI", 8f, FontStyle.Bold),
            ForeColor = Slate500,
            Location = new Point(0, 96),
            AutoSize = true
        };

        string defaultDir = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "Programs",
            "MyPass"
        );
        txtPath = new TextBox
        {
            Text = defaultDir,
            Location = new Point(0, 118),
            Size = new Size(254, 26),
            Font = new Font("Segoe UI", 9.2f)
        };
        Button btnBrowse = new Button();
        StyleSecondaryButton(btnBrowse, "Browse...");
        btnBrowse.Size = new Size(84, 26);
        btnBrowse.Location = new Point(262, 117);
        btnBrowse.Click += (s, e) =>
        {
            using (FolderBrowserDialog fbd = new FolderBrowserDialog())
            {
                fbd.SelectedPath = txtPath.Text;
                if (fbd.ShowDialog(this) == DialogResult.OK && !string.IsNullOrWhiteSpace(fbd.SelectedPath))
                {
                    txtPath.Text = fbd.SelectedPath;
                }
            }
        };

        Label lblOpts = new Label
        {
            Text = "SHORTCUT OPTIONS",
            Font = new Font("Segoe UI", 8f, FontStyle.Bold),
            ForeColor = Slate500,
            Location = new Point(0, 168),
            AutoSize = true
        };
        chkDesktop = new CheckBox
        {
            Text = "Create a Desktop shortcut",
            Checked = true,
            Location = new Point(0, 192),
            AutoSize = true,
            ForeColor = Slate900
        };
        chkStartMenu = new CheckBox
        {
            Text = "Create a Start Menu shortcut",
            Checked = true,
            Location = new Point(0, 222),
            AutoSize = true,
            ForeColor = Slate900
        };

        p1.Controls.AddRange(new Control[] { lblFolder, txtPath, btnBrowse, lblOpts, chkDesktop, chkStartMenu });
        pages[1] = p1;

        // Page 2: Installing
        Panel p2 = new Panel { Dock = DockStyle.Fill };
        p2.Controls.Add(MakeHeading("Installing MyPass...", 0));
        p2.Controls.Add(MakeBody("Please wait while MyPass is installed on your computer.", 42, 42));

        lblProgressStatus = new Label
        {
            Text = "Preparing installation...",
            ForeColor = Slate900,
            Font = new Font("Segoe UI", 9.5f, FontStyle.Regular),
            Location = new Point(0, 118),
            Size = new Size(344, 24)
        };
        progressBar = new ProgressBar
        {
            Location = new Point(0, 148),
            Size = new Size(344, 22),
            Minimum = 0,
            Maximum = 100,
            Value = 10
        };
        p2.Controls.AddRange(new Control[] { lblProgressStatus, progressBar });
        pages[2] = p2;

        // Page 3: Finish
        Panel p3 = new Panel { Dock = DockStyle.Fill };
        p3.Controls.Add(MakeHeading("Installation Complete!", 0));
        lblFinishSummary = MakeBody("", 44, 140);
        chkLaunchNow = new CheckBox
        {
            Text = "Launch MyPass v" + Version + " now",
            Checked = true,
            Location = new Point(0, 198),
            AutoSize = true,
            Font = new Font("Segoe UI", 9.5f, FontStyle.Bold),
            ForeColor = Slate900
        };
        chkSetupExtension = new CheckBox
        {
            Text = "Open bundled Chrome / Edge extension folder to set up autofill",
            Checked = true,
            Location = new Point(0, 228),
            AutoSize = true,
            Font = new Font("Segoe UI", 9f, FontStyle.Regular),
            ForeColor = Slate900
        };
        p3.Controls.AddRange(new Control[] { lblFinishSummary, chkLaunchNow, chkSetupExtension });
        pages[3] = p3;

        foreach (Panel p in pages) contentPanel.Controls.Add(p);
    }

    Label MakeHeading(string text, int y)
    {
        return new Label
        {
            Text = text,
            Font = new Font("Segoe UI", 15f, FontStyle.Bold),
            ForeColor = Slate900,
            Location = new Point(0, y),
            Size = new Size(344, 34)
        };
    }

    Label MakeBody(string text, int y, int height)
    {
        return new Label
        {
            Text = text,
            Font = new Font("Segoe UI", 9.5f),
            ForeColor = Slate500,
            Location = new Point(0, y),
            Size = new Size(344, height)
        };
    }

    void StylePrimaryButton(Button btn, string label)
    {
        btn.Text = label;
        btn.Size = new Size(88, 32);
        btn.FlatStyle = FlatStyle.Flat;
        btn.FlatAppearance.BorderSize = 0;
        btn.BackColor = Coral;
        btn.ForeColor = Color.White;
        btn.Font = new Font("Segoe UI", 9.2f, FontStyle.Bold);
        btn.Cursor = Cursors.Hand;
        btn.MouseEnter += (s, e) => btn.BackColor = CoralDark;
        btn.MouseLeave += (s, e) => btn.BackColor = Coral;
    }

    void StyleSecondaryButton(Button btn, string label)
    {
        btn.Text = label;
        btn.Size = new Size(82, 32);
        btn.FlatStyle = FlatStyle.Flat;
        btn.FlatAppearance.BorderColor = BorderGray;
        btn.FlatAppearance.BorderSize = 1;
        btn.BackColor = Color.White;
        btn.ForeColor = Slate900;
        btn.Font = new Font("Segoe UI", 9f);
        btn.Cursor = Cursors.Hand;
    }

    void ShowStep(int step)
    {
        currentStep = step;
        for (int i = 0; i < pages.Length; i++)
        {
            pages[i].Visible = (i == step);
            stepLabels[i].ForeColor = (i == step) ? Color.White : Color.FromArgb(254, 202, 202);
            stepLabels[i].Font = new Font("Segoe UI", 9.5f, (i == step) ? FontStyle.Bold : FontStyle.Regular);
        }

        btnBack.Visible = (step == 1);
        btnCancel.Visible = (step < 3);
        btnCancel.Enabled = (step != 2);
        btnPrimary.Enabled = (step != 2);

        if (step == 0) btnPrimary.Text = "Next >";
        else if (step == 1) btnPrimary.Text = "Install";
        else if (step == 2) btnPrimary.Text = "Installing...";
        else btnPrimary.Text = "Finish";
    }

    void OnPrimaryClick(object sender, EventArgs e)
    {
        if (currentStep == 0)
        {
            ShowStep(1);
        }
        else if (currentStep == 1)
        {
            string dir = txtPath.Text.Trim();
            if (string.IsNullOrEmpty(dir))
            {
                MessageBox.Show(this, "Please choose a valid install folder.", "MyPass Setup", MessageBoxButtons.OK, MessageBoxIcon.Warning);
                return;
            }
            StartInstallation(dir, chkDesktop.Checked, chkStartMenu.Checked);
        }
        else if (currentStep == 3)
        {
            string dir = txtPath.Text.Trim();
            if (chkSetupExtension.Checked)
            {
                string extDir = Path.Combine(dir, "extensions", "mypass-browser");
                if (Directory.Exists(extDir))
                {
                    Process.Start(new ProcessStartInfo("explorer.exe", "\"" + extDir + "\"") { UseShellExecute = true });
                }
            }
            if (chkLaunchNow.Checked)
            {
                string exe = Path.Combine(dir, "MyPass.exe");
                if (File.Exists(exe))
                {
                    Process.Start(new ProcessStartInfo(exe) { WorkingDirectory = dir, UseShellExecute = true });
                }
            }
            Close();
        }
    }

    void UpdateProgress(int value, string status)
    {
        if (InvokeRequired)
        {
            BeginInvoke(new Action(() => UpdateProgress(value, status)));
            return;
        }
        progressBar.Value = Math.Min(100, Math.Max(0, value));
        lblProgressStatus.Text = status;
    }

    void StartInstallation(string installDir, bool desktopShortcut, bool startShortcut)
    {
        isInstalling = true;
        ShowStep(2);

        Thread worker = new Thread(() =>
        {
            try
            {
                UpdateProgress(15, "Closing any running MyPass processes...");
                KillRunning("MyPass");
                KillRunning("mypass-tauri");
                KillRunning("mypass-gui");
                KillRunning("mypass-host");
                Thread.Sleep(250);

                UpdateProgress(35, "Extracting MyPass v" + Version + " files...");
                Directory.CreateDirectory(installDir);
                string legacyExe = Path.Combine(installDir, "mypass-gui.exe");
                if (File.Exists(legacyExe)) { try { File.Delete(legacyExe); } catch { } }
                ExtractEmbeddedZip("payload.zip", installDir);

                string targetExe = Path.Combine(installDir, "MyPass.exe");
                string iconPath = Path.Combine(installDir, "logo.ico");
                string uninstallPath = Path.Combine(installDir, "uninstall.ps1");

                UpdateProgress(72, "Creating shortcuts...");
                if (desktopShortcut)
                {
                    CreateShortcut(
                        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "MyPass.lnk"),
                        targetExe, installDir, iconPath
                    );
                }
                if (startShortcut)
                {
                    CreateShortcut(
                        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "MyPass.lnk"),
                        targetExe, installDir, iconPath
                    );
                }

                UpdateProgress(90, "Registering MyPass in Windows Apps & Features...");
                RegisterUninstall(installDir, targetExe, uninstallPath);

                UpdateProgress(100, "Done!");
                Thread.Sleep(250);

                BeginInvoke(new Action(() =>
                {
                    isInstalling = false;
                    lblFinishSummary.Text =
                        "MyPass v" + Version + " has been installed to:\n" +
                        installDir + "\n\n" +
                        "Tip: Open Settings inside MyPass to connect Chrome / Edge autofill in 1 click.";
                    ShowStep(3);
                }));
            }
            catch (Exception ex)
            {
                BeginInvoke(new Action(() =>
                {
                    isInstalling = false;
                    MessageBox.Show(this, "Installation failed:\n" + ex.Message, "MyPass Setup Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
                    ShowStep(1);
                }));
            }
        });
        worker.IsBackground = true;
        worker.Start();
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
            key.SetValue("URLInfoAbout", Website);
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

# 3. Compile single-file setup wizard executable with embedded icon, logo.png, and payload.zip
$csc = "C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if (-not (Test-Path $csc)) {
    throw "Built-in .NET C# compiler not found at $csc"
}

$setupExe = Join-Path $outDir "MyPass-Setup-$version.exe"
if (Test-Path $setupExe) { Remove-Item -Force $setupExe }

& $csc /nologo /optimize+ /target:winexe `
    "/win32icon:$logoIco" `
    "/resource:$payloadZip,payload.zip" `
    "/resource:$logoPng,logo.png" `
    "/out:$setupExe" `
    /r:System.Windows.Forms.dll `
    /r:System.Drawing.dll `
    /r:System.IO.Compression.dll `
    /r:System.IO.Compression.FileSystem.dll `
    $csPath

if ($LASTEXITCODE -ne 0 -or -not (Test-Path $setupExe)) {
    throw "csc.exe failed with exit code $LASTEXITCODE"
}

Remove-Item -Recurse -Force $stageDir

Write-Host ""
Write-Host "Setup Wizard executable generated successfully!" -ForegroundColor Green
Get-Item $setupExe | Select-Object FullName, @{Name='SizeMB';Expression={[math]::Round($_.Length / 1MB, 2)}}
