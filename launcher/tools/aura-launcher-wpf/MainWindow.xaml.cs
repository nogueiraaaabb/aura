using System;
using System.Collections.Generic;
using System.IO;
using System.Windows;
using System.Windows.Controls;

namespace AuraSettings
{
    public partial class MainWindow : Window
    {
        private readonly string _settingsPath;
        private readonly string _backupDir;
        private IniConfigManager _configManager;

        public MainWindow()
        {
            InitializeComponent();

            var baseDir = AppDomain.CurrentDomain.BaseDirectory;
            // Navigate from tools/aura-launcher-wpf/bin/Release/net8.0-windows/ up to AURA root folder
            var rootDir = Path.GetFullPath(Path.Combine(baseDir, "..", "..", "..", "..", ".."));
            
            // If running directly from source directory or build output, adjust accordingly:
            // Let's verify standard relative paths or check if data folder exists relative to current working directory or baseDir.
            if (!Directory.Exists(Path.Combine(rootDir, "data")) && Directory.Exists(Path.Combine(baseDir, "data")))
            {
                rootDir = baseDir;
            }

            _settingsPath = Path.Combine(rootDir, "data", "7952987A", "settings.ini");
            _backupDir = Path.Combine(rootDir, "data", "7952987A", "backups");

            _configManager = new IniConfigManager(_settingsPath, _backupDir);
            LoadValues();
        }

        private void LoadValues()
        {
            var data = _configManager.LoadSettings();

            var root = data.ContainsKey("") ? data[""] : new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            var picture = data.ContainsKey("picture") ? data["picture"] : new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);

            SetComboBoxValue(CbResolution, GetValue(root, "resolution", "1920x1080"));
            SetComboBoxValue(CbUpscaler, GetValue(root, "upscaler", "fsr"));
            SetComboBoxValue(CbUpscalerMode, GetValue(root, "upscaler_mode", "performance"));
            SetComboBoxValue(CbFrameGeneration, GetValue(root, "frame_generation", "off"));
            SetComboBoxValue(CbTaa, GetValue(root, "taa", "2"));
            SetComboBoxValue(CbTextureQuality, GetValue(root, "texture_quality", "low"));
            SetComboBoxValue(CbRtDirShadows, GetValue(root, "rt_directional_shadows", "low"));
            SetComboBoxValue(CbRtLocalShadows, GetValue(root, "rt_local_shadows", "low"));
            SetComboBoxValue(CbBvhQuality, GetValue(root, "bvh_quality", "low"));

            SetComboBoxValue(CbDrawScale, GetValue(picture, "draw_scale", "50%"));
            TxtSharpening.Text = GetValue(picture, "upscaler_sharpening", "0.6");
        }

        private string GetValue(Dictionary<string, string> dict, string key, string fallback)
        {
            return dict.TryGetValue(key, out var val) && !string.IsNullOrEmpty(val) ? val : fallback;
        }

        private void SetComboBoxValue(ComboBox cb, string value)
        {
            foreach (ComboBoxItem item in cb.Items)
            {
                if (item.Content?.ToString()?.Equals(value, StringComparison.OrdinalIgnoreCase) == true)
                {
                    cb.SelectedItem = item;
                    return;
                }
            }
            cb.SelectedIndex = 0;
        }

        private string GetComboBoxText(ComboBox cb)
        {
            if (cb.SelectedItem is ComboBoxItem item && item.Content != null)
            {
                return item.Content.ToString()!;
            }
            return cb.Text.Trim();
        }

        private void BtnReload_Click(object sender, RoutedEventArgs e)
        {
            LoadValues();
            MessageBox.Show("Settings reloaded successfully.", "AURA Settings", MessageBoxButton.OK, MessageBoxImage.Information);
        }

        private void BtnSave_Click(object sender, RoutedEventArgs e)
        {
            try
            {
                var rootUpdates = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase)
                {
                    ["resolution"] = GetComboBoxText(CbResolution),
                    ["upscaler"] = GetComboBoxText(CbUpscaler),
                    ["upscaler_mode"] = GetComboBoxText(CbUpscalerMode),
                    ["frame_generation"] = GetComboBoxText(CbFrameGeneration),
                    ["frame_rate"] = "30", // Locked at 30
                    ["taa"] = GetComboBoxText(CbTaa),
                    ["texture_quality"] = GetComboBoxText(CbTextureQuality),
                    ["rt_directional_shadows"] = GetComboBoxText(CbRtDirShadows),
                    ["rt_local_shadows"] = GetComboBoxText(CbRtLocalShadows),
                    ["bvh_quality"] = GetComboBoxText(CbBvhQuality)
                };

                var sharpeningVal = string.IsNullOrWhiteSpace(TxtSharpening.Text) ? "0.6" : TxtSharpening.Text.Trim();

                var pictureUpdates = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase)
                {
                    ["upscaler_sharpening"] = sharpeningVal,
                    ["draw_scale"] = GetComboBoxText(CbDrawScale)
                };

                var sectionUpdates = new Dictionary<string, Dictionary<string, string>>(StringComparer.OrdinalIgnoreCase)
                {
                    ["picture"] = pictureUpdates
                };

                _configManager.SaveSettings(rootUpdates, sectionUpdates);

                MessageBox.Show("Settings saved successfully! A backup was created in backups folder.", "AURA Settings", MessageBoxButton.OK, MessageBoxImage.Information);
            }
            catch (Exception ex)
            {
                MessageBox.Show($"Error saving settings: {ex.Message}", "Error", MessageBoxButton.OK, MessageBoxImage.Error);
            }
        }
    }
}
