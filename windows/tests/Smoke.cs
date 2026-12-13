using System;
namespace LarOS {
    internal static class Smoke {
        public static void Main() {
            var host = new Host();
            host.Progress = (key, size) => { if (size % 50 == 0) Console.WriteLine(key + " " + size); };
            if (!Host.Available()) throw new Exception("WSL required");
            if (host.Registered()) throw new Exception("Use a clean, disposable Windows runner");
            host.Start();
            if (!host.Active || !Host.Healthy()) throw new Exception("Unhealthy");
            host.Stop();
            host.Start();
            host.Stop();
        }
    }
}
