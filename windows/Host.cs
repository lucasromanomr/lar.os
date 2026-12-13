using System;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Reflection;
using System.Text;
using System.Threading;
using Microsoft.Win32;

namespace LarOS {
    internal sealed class Host {
        internal const string Panel = "http://127.0.0.1:3100/";
        internal static readonly string Wsl = Path.Combine(Environment.SystemDirectory, "wsl.exe");
        const string Root = @"Software\Microsoft\Windows\CurrentVersion\Lxss";
        const string Guest = "--distribution LarOS --user root --cd / --exec ";
        readonly string home = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "LarOS");
        string Linux { get { return Path.Combine(home, "Linux"); } }
        string Marker { get { return Path.Combine(home, "imported"); } }
        string Configured { get { return Path.Combine(home, "configured"); } }
        Process keeper;
        string instance;
        internal string Phase = "check";
        internal Action<string, int> Progress = delegate {};
        internal bool Active { get { return keeper != null && !keeper.HasExited; } }

        internal static string Read(string key) {
            using (var reader = new StreamReader(Assembly.GetExecutingAssembly().GetManifestResourceStream(key)))
                return reader.ReadToEnd().Replace("\r\n", "\n");
        }

        internal static string Arch() {
            string arch = Environment.GetEnvironmentVariable("PROCESSOR_ARCHITEW6432")
                ?? Environment.GetEnvironmentVariable("PROCESSOR_ARCHITECTURE");
            if (arch == "AMD64") return "amd64";
            if (arch == "ARM64") return "arm64";
            throw new PlatformNotSupportedException();
        }

        void Stage(string key) {
            Phase = key;
            Progress(key, 0);
        }

        internal bool Registered() {
            using (var root = Registry.CurrentUser.OpenSubKey(Root)) {
                if (root == null) return false;
                foreach (string name in root.GetSubKeyNames()) {
                    using (var item = root.OpenSubKey(name)) {
                        if (item == null || !String.Equals(item.GetValue("DistributionName") as string,
                            "LarOS", StringComparison.OrdinalIgnoreCase)) continue;
                        string path = item.GetValue("BasePath") as string ?? "";
                        if (path.StartsWith(@"\\?\", StringComparison.Ordinal)) path = path.Substring(4);
                        if (!String.Equals(path.TrimEnd('\\'), Linux, StringComparison.OrdinalIgnoreCase)
                            || !Object.Equals(item.GetValue("Version"), 2) || !File.Exists(Marker)) {
                            Phase = "conflict";
                            throw new InvalidOperationException("LarOS distribution conflict");
                        }
                        return true;
                    }
                }
            }
            return false;
        }

        static Process Launch(string args, string script) {
            // The framework can otherwise write a UTF-8 BOM before bash input.
            if (Console.InputEncoding.GetPreamble().Length != 0) {
                try { Console.InputEncoding = new UTF8Encoding(false); }
                catch (IOException) { /* A desktop process can have no console. */ }
            }
            var info = new ProcessStartInfo(Wsl, args) {
                UseShellExecute = false, CreateNoWindow = true, RedirectStandardInput = true,
                RedirectStandardOutput = true, RedirectStandardError = true
            };
            var process = Process.Start(info);
            process.OutputDataReceived += Log;
            process.ErrorDataReceived += Log;
            process.BeginOutputReadLine();
            process.BeginErrorReadLine();
            if (script != null) {
                byte[] data = Encoding.UTF8.GetBytes(script);
                process.StandardInput.BaseStream.Write(data, 0, data.Length);
            }
            process.StandardInput.Close();
            return process;
        }

        static void Log(object sender, DataReceivedEventArgs e) {
            if (e.Data != null) Console.WriteLine(e.Data.Replace("\0", ""));
        }

        static void Run(string args, int seconds, string script = null) {
            using (var process = Launch(args, script)) {
                if (!process.WaitForExit(seconds * 1000)) {
                    process.Kill();
                    throw new TimeoutException();
                }
                process.WaitForExit();
                if (process.ExitCode != 0) throw new InvalidOperationException("WSL " + process.ExitCode);
            }
        }

        internal static bool Available() {
            if (!Environment.Is64BitOperatingSystem || !File.Exists(Wsl)) return false;
            try { Run("--version", 20); return true; }
            catch (InvalidOperationException) { return false; }
        }

        void Import() {
            Stage("space");
            Directory.CreateDirectory(home);
            if (Directory.Exists(Linux) || File.Exists(Marker) || File.Exists(Configured)) {
                Phase = "conflict";
                throw new InvalidOperationException("Existing Linux storage");
            }
            if (new DriveInfo(Path.GetPathRoot(home)).AvailableFreeSpace < 6L * 1024 * 1024 * 1024)
                throw new IOException("Insufficient free space");
            string archive = Path.Combine(home, Guid.NewGuid().ToString("N") + ".tar.gz");
            try {
                Stage("download");
                string[] image = Array.Find(Read("images.txt").Split('\n'),
                    row => row.StartsWith(Arch() + " ", StringComparison.Ordinal)).Split(' ');
                GuestImage.Fetch(image[1], archive, image[2], mb => Progress(Phase, mb));
                Stage("import");
                File.WriteAllText(Marker, "LarOS WSL 2");
                try { Run("--import LarOS \"" + Linux + "\" \"" + archive + "\" --version 2", 600); }
                catch {
                    if (!Directory.Exists(Linux)) File.Delete(Marker);
                    throw;
                }
                if (!Registered()) throw new InvalidOperationException("Import failed");
            } finally { File.Delete(archive); }
        }

        internal void Start() {
            Stage("check");
            if (!Registered()) Import();
            if (!File.Exists(Configured)) {
                Stage("configure");
                Run(Guest + "/bin/bash -s", 120, "set -e\ncat > /etc/wsl.conf <<'END'\n" +
                    GuestImage.Config + "END\nsync\n");
                Run("--terminate LarOS", 90);
                Thread.Sleep(2000);
                File.WriteAllText(Configured, "1");
            }
            Stage("services");
            if (!Active) keeper = Launch(Guest + "/bin/sleep infinity", null);
            // Verify the forwarded port belongs to this guest, even if another
            // local service also returns "ok" at /api/health.
            instance = Guid.NewGuid().ToString("N");
            Run(Guest + "/bin/bash -s", 1200, "instance=" + instance + "\n" + Read("start.sh"));
            Stage("forward");
            for (int i = 0; i < 45; i++) {
                if (Active && Healthy()) { Stage("ready"); return; }
                Thread.Sleep(1000);
            }
            throw new TimeoutException();
        }

        internal bool Healthy() {
            return instance != null && Matches("api/health", "ok") && Matches("windows-instance.txt", instance);
        }

        static bool Matches(string path, string expected) {
            var request = (HttpWebRequest)WebRequest.Create(Panel + path);
            request.CachePolicy = new System.Net.Cache.RequestCachePolicy(System.Net.Cache.RequestCacheLevel.NoCacheNoStore);
            request.Proxy = null;
            request.AllowAutoRedirect = false;
            request.Timeout = request.ReadWriteTimeout = 2000;
            try {
                using (var response = (HttpWebResponse)request.GetResponse())
                using (var reader = new StreamReader(response.GetResponseStream()))
                {
                    if (response.StatusCode != HttpStatusCode.OK) return false;
                    foreach (char c in expected) if (reader.Read() != c) return false;
                    return reader.Read() == -1;
                }
            } catch (WebException) { return false; }
            catch (IOException) { return false; }
        }

        internal void Stop() {
            Stage("stop");
            if (!Registered()) return;
            if (Active) Run(Guest + "/bin/bash -s", 120,
                "set -e\nif systemctl is-active --quiet lar; then systemctl stop lar; fi\n" +
                "if systemctl is-active --quiet docker; then systemctl stop docker.service docker.socket; fi\nsync\n");
            Run("--terminate LarOS", 90);
            if (keeper != null) keeper.Dispose();
            keeper = null;
            Stage("idle");
        }
    }
}
