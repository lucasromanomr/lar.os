using Microsoft.Win32;
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Threading;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Forms = System.Windows.Forms;

[assembly: AssemblyTitle("LarOS for Windows")]
[assembly: AssemblyProduct("LarOS")]
[assembly: AssemblyVersion("0.3.4.1")]
[assembly: AssemblyInformationalVersion("0.3.4-alpha.1")]

namespace LarOS {
    internal sealed class Launcher {
        readonly Host host = new Host();
        readonly Dictionary<string,string> text;
        readonly Window window;
        readonly TextBlock title, hint;
        readonly Button primary, stop;
        readonly ProgressBar progress;
        readonly Forms.NotifyIcon tray;
        bool busy, ready, missing, polling;

        [STAThread]
        public static void Main() {
            bool first;
            using (var guard = new Mutex(true, @"Local\LarOS.Windows.Launcher", out first)) {
                var app = new Application();
                var ui = new Launcher(CultureInfo.CurrentUICulture.TwoLetterISOLanguageName);
                if (!first) { MessageBox.Show(ui.text["already"], "LarOS"); return; }
                ui.window.Loaded += async delegate { await ui.Check(); };
                app.Run(ui.window);
                ui.tray.Dispose();
            }
        }

        internal Launcher(string language) {
            text = new JavaScriptSerializer().Deserialize<Dictionary<string, Dictionary<string,string>>>(
                Host.Read("windows.json"))[language == "pt" ? "pt-BR" : "en"];
            window = (Window)XamlReader.Parse(Host.Read("Launcher.xaml"));
            if (Object.Equals(Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                    "AppsUseLightTheme", 1), 0)) {
                window.Resources["surface"] = new SolidColorBrush(Color.FromRgb(42,42,47));
                window.Resources["label"] = new SolidColorBrush(Color.FromRgb(245,245,247));
                window.Resources["secondary"] = new SolidColorBrush(Color.FromArgb(190,245,245,247));
                window.Resources["fill"] = new SolidColorBrush(Color.FromArgb(90,118,118,128));
            }
            using (var png = Assembly.GetExecutingAssembly().GetManifestResourceStream("logo.png")) {
                window.Icon = BitmapFrame.Create(png, BitmapCreateOptions.None, BitmapCacheOption.OnLoad);
                ((Image)window.FindName("Logo")).Source = window.Icon;
            }
            ((TextBlock)window.FindName("Subtitle")).Text = text["subtitle"];
            title = (TextBlock)window.FindName("Status");
            hint = (TextBlock)window.FindName("Hint");
            primary = (Button)window.FindName("Primary");
            stop = (Button)window.FindName("Stop");
            progress = (ProgressBar)window.FindName("Progress");
            stop.Content = text["stopButton"];
            primary.Click += async delegate {
                if (ready) {
                    if (!await Task.Run(() => host.Healthy()) || !ready) {
                        if (ready) Display("failed", "error_forward", "retry");
                        return;
                    }
                    try { Process.Start(new ProcessStartInfo(Host.Panel) { UseShellExecute = true }); }
                    catch (Exception) { hint.Text = text["browser"]; }
                } else if (missing) await InstallWsl();
                else await Manage(true);
            };
            stop.Click += async delegate { await Manage(false); };
            tray = new Forms.NotifyIcon {
                Icon = System.Drawing.Icon.ExtractAssociatedIcon(Assembly.GetExecutingAssembly().Location),
                Text = "LarOS", BalloonTipText = text["tray"]
            };
            tray.Click += delegate {
                window.Show();
                window.WindowState = WindowState.Normal;
                window.Activate();
                tray.Visible = false;
            };
            window.Closing += (sender, e) => {
                if (!busy && !host.Active) return;
                e.Cancel = true;
                tray.Visible = true;
                window.Hide();
                tray.ShowBalloonTip(2500);
            };
            host.Progress = (phase, size) => window.Dispatcher.Invoke(new Action(() => {
                title.Text = text[phase] + (size > 0 ? "  " + size + " MiB" : "");
            }));
            var timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(12) };
            timer.Tick += async delegate {
                if (!ready || busy || polling) return;
                polling = true;
                bool ok = host.Active && await Task.Run(() => host.Healthy());
                if (!ok && ready && !busy) Display("failed", "error_ready", "retry");
                polling = false;
            };
            timer.Start();
            Waiting("check");
        }

        void Waiting(string phase) {
            busy = true;
            ready = false;
            title.Text = text[phase];
            hint.Text = text["wait"];
            primary.Visibility = stop.Visibility = Visibility.Collapsed;
            progress.Visibility = Visibility.Visible;
            progress.IsIndeterminate = SystemParameters.ClientAreaAnimation;
        }

        internal void Display(string status, string detail, string action) {
            busy = false;
            ready = status == "ready";
            title.Text = text[status];
            hint.Text = text[detail];
            progress.Visibility = Visibility.Collapsed;
            progress.IsIndeterminate = false;
            primary.Content = text[action];
            primary.Visibility = Visibility.Visible;
            stop.Visibility = host.Active ? Visibility.Visible : Visibility.Collapsed;
            if (!window.IsVisible && tray.Visible) tray.ShowBalloonTip(3000, "LarOS", title.Text, Forms.ToolTipIcon.Info);
            primary.Focus();
        }

        async Task Check() {
            try {
                Host.Arch();
                missing = !await Task.Run(() => Host.Available());
                if (missing) Display("missing","missingHint","installWsl");
                else if (host.Registered()) Display("idle","idleHint","start");
                else Display("intro","introHint","install");
            } catch (Exception) { Display("failed", "error_" + host.Phase, "retry"); }
        }

        async Task InstallWsl() {
            Waiting("check");
            try {
                using (var process = Process.Start(new ProcessStartInfo(Host.Wsl, "--install --no-distribution") {
                    UseShellExecute = true, Verb = "runas"
                })) {
                    await Task.Run(() => process.WaitForExit());
                }
                await Check();
                if (missing) hint.Text = text["restart"];
            } catch (Exception) { Display("missing", "missingHint", "installWsl"); }
        }

        async Task Manage(bool start) {
            Waiting(start ? "check" : "stop");
            try {
                await Task.Run(() => { if (start) host.Start(); else host.Stop(); });
                if (start) Display("ready", "readyHint", "open");
                else Display("idle", "idleHint", "start");
            } catch (Exception) { Display("failed", "error_" + host.Phase, "retry"); }
        }

        internal Window View { get { return window; } }
    }
}
