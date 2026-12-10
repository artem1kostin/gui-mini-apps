using System.Diagnostics;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Data;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Navigation;
using System.Windows.Shapes;

namespace MultithreadedWpfApp
{
    /// <summary>
    /// Interaction logic for MainWindow.xaml
    /// </summary>
    public partial class MainWindow : Window
    {
        private static readonly Random _rnd = new Random();

        public MainWindow()
        {
            InitializeComponent();
        }

        private void MenuFileExitItem_Click(object sender, RoutedEventArgs e)
        {
            Close();
        }

        private async void Button_Click(object sender, RoutedEventArgs e)
        {
            if (sender == buttonA)
            {
                await RunLongOperationAsync(buttonA, progressBarA);
            }
            else if (sender == buttonB)
            {
                await RunLongOperationAsync(buttonB, progressBarB);
            }
            else if (sender == buttonC)
            {
                var progress = new Progress<int>(percent => progressBarC.Value = percent);

                try
                {
                    EmulateWork(progress);
                }
                finally
                {
                    buttonC.IsEnabled = true;
                    progressBarC.Value = 0;
                }

                progressBarC.Value = 0;
            }
        }

        private async Task RunLongOperationAsync(Button button, ProgressBar bar)
        {
            button.IsEnabled = false;
            bar.Value = 0;

            var progress = new Progress<int>(percent => bar.Value = percent);

            try
            {
                await Task.Run(() => EmulateWork(progress));
            }
            finally
            {
                button.IsEnabled = true;
                bar.Value = 0;
            }
        }

        private static void EmulateWork(IProgress<int> progress)
        {
            var duration = TimeSpan.FromSeconds(_rnd.Next(10, 31));
            var sw = Stopwatch.StartNew();
            int lastPercent = -1;
            long iterations = 0;

            while (true)
            {
                iterations++;

                TimeSpan elapsed = sw.Elapsed;
                if (elapsed >= duration)
                {
                    break;
                }

                int percent = (int)(elapsed.TotalMilliseconds * 100 / duration.TotalMilliseconds);
                if (percent != lastPercent)
                {
                    lastPercent = percent;
                    progress.Report(percent);
                }
            }
        }
    }
}