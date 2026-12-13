using System;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace LarOS {
    internal static class Layout {
        [STAThread]
        public static void Main() {
            var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
            foreach (var language in new [] { "pt", "en" }) {
                var ui = new Launcher(language);
                var window = ui.View;
                foreach (var state in new [] { "intro", "ready", "missing" }) {
                    ui.Display(state, state + "Hint", state == "ready" ? "open" : state == "missing" ? "installWsl" : "install");
                    if (state == "ready") ((Button)window.FindName("Stop")).Visibility = Visibility.Visible;
                    window.Show();
                    window.UpdateLayout();
                    var root = (FrameworkElement)window.Content;
                    if (root.ActualHeight > 560 || root.ActualHeight < 180) throw new Exception("Unexpected height");
                    var bitmap = new RenderTargetBitmap((int)window.ActualWidth, (int)window.ActualHeight, 96, 96, PixelFormats.Pbgra32);
                    bitmap.Render(window);
                    var png = new PngBitmapEncoder();
                    png.Frames.Add(BitmapFrame.Create(bitmap));
                    using (var file = File.Create(language + "-" + state + ".png")) png.Save(file);
                }
                window.Close();
            }
            app.Shutdown();
        }
    }
}
