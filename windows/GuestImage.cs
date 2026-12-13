using System;
using System.IO;
using System.Net;
using System.Security.Cryptography;

namespace LarOS {
    // Only for the two pinned Canonical images. Never unpack Linux paths onto NTFS.
    internal static class GuestImage {
        internal const string Config =
            "[boot]\nsystemd=true\n[automount]\nenabled=false\nmountFsTab=false\n" +
            "[interop]\nenabled=false\nappendWindowsPath=false\n[user]\ndefault=root\n";

        internal static void Fetch(string url, string target, string expected, Action<int> progress) {
            var request = (HttpWebRequest)WebRequest.Create(url);
            request.Timeout = 60000;
            request.ReadWriteTimeout = 60000;
            using (var response = request.GetResponse())
            using (var input = response.GetResponseStream())
            using (var file = new FileStream(target, FileMode.CreateNew, FileAccess.ReadWrite, FileShare.None)) {
                if (response.ResponseUri.Scheme != "https") throw new InvalidDataException();
                var buffer = new byte[131072];
                int count, last = -1;
                while ((count = input.Read(buffer, 0, buffer.Length)) > 0) {
                    file.Write(buffer, 0, count);
                    if (file.Length > 700L * 1024 * 1024) throw new InvalidDataException();
                    int mb = (int)(file.Length / 1048576);
                    if (last != mb) { progress(mb); last = mb; }
                }
                Verify(file, expected);
            }
        }

        internal static void Verify(Stream file, string expected) {
            file.Position = 0;
            using (var hash = SHA256.Create()) {
                string actual = BitConverter.ToString(hash.ComputeHash(file)).Replace("-", "").ToLowerInvariant();
                if (actual != expected) throw new InvalidDataException("SHA-256");
            }
        }

    }
}
