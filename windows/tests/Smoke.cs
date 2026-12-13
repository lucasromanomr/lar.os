using System;
using System.IO;
using System.Net;
using System.Text;
using System.Web.Script.Serialization;

namespace LarOS {
    // Run only in a clean, disposable Windows user account on a CI runner.
    internal static class Smoke {
        static readonly JavaScriptSerializer Json = new JavaScriptSerializer();
        static readonly string Owner = Json.Serialize(new { username = "testowner", password = Guid.NewGuid().ToString("N") });
        static CookieContainer cookies;

        static string Api(string path, string body = null) {
            var request = (HttpWebRequest)WebRequest.Create(Host.Panel + "api/v1/" + path);
            request.CookieContainer = cookies;
            request.Proxy = null;
            request.Timeout = 60000;
            if (body != null) {
                request.Method = "POST";
                request.ContentType = "application/json";
                var data = Encoding.UTF8.GetBytes(body);
                using (var stream = request.GetRequestStream()) stream.Write(data, 0, data.Length);
            }
            using (var response = request.GetResponse())
            using (var reader = new StreamReader(response.GetResponseStream())) return reader.ReadToEnd();
        }

        static void Test(Host host, string method) {
            host.Start();
            if (!host.Active || !host.Healthy()) throw new Exception("Unhealthy");
            cookies = new CookieContainer();
            Api("auth/" + method, Owner);
            if (!Api("apps").Contains("\"dockerAvailable\":true")) throw new Exception("Missing Docker");
            var catalog = Json.Deserialize<object[]>(Api("store/apps?source=laros.local"));
            if (catalog.Length != 65 || !Api("apps/plan?storeId=laros--memos").Contains("\"supported\":true"))
                throw new Exception("Missing local Store or Memos plan");
            Console.WriteLine(method + " verified over localhost, Docker and 65 Store apps ready");
            host.Stop();
            if (host.Active) throw new Exception("Server still active");
        }

        public static void Main() {
            var host = new Host();
            host.Progress = (key, size) => { if (size % 50 == 0) Console.WriteLine(key + " " + size); };
            if (!Host.Available()) throw new Exception("WSL required");
            if (host.Registered()) throw new Exception("Use a clean, disposable Windows runner");
            Test(host, "setup");
            Test(host, "login");
        }
    }
}
