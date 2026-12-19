using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

namespace AuraSettings
{
    public class IniConfigManager
    {
        private readonly string _settingsPath;
        private readonly string _backupDir;

        public IniConfigManager(string settingsPath, string backupDir)
        {
            _settingsPath = settingsPath;
            _backupDir = backupDir;
        }

        public Dictionary<string, Dictionary<string, string>> LoadSettings()
        {
            var result = new Dictionary<string, Dictionary<string, string>>(StringComparer.OrdinalIgnoreCase);
            var currentSection = string.Empty;

            if (!File.Exists(_settingsPath))
                return result;

            if (!result.ContainsKey(currentSection))
                result[currentSection] = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);

            foreach (var line in File.ReadAllLines(_settingsPath))
            {
                var trimmed = line.Trim();
                if (string.IsNullOrEmpty(trimmed) || trimmed.StartsWith(";") || trimmed.StartsWith("#"))
                    continue;

                if (trimmed.StartsWith("[") && trimmed.EndsWith("]"))
                {
                    currentSection = trimmed.Substring(1, trimmed.Length - 2).Trim();
                    if (!result.ContainsKey(currentSection))
                        result[currentSection] = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
                    continue;
                }

                var parts = trimmed.Split(new[] { '=' }, 2);
                if (parts.Length == 2)
                {
                    var key = parts[0].Trim();
                    var val = parts[1].Trim();
                    result[currentSection][key] = val;
                }
            }

            return result;
        }

        public void SaveSettings(Dictionary<string, string> rootUpdates, Dictionary<string, Dictionary<string, string>> sectionUpdates)
        {
            CreateBackup();

            if (!File.Exists(_settingsPath))
            {
                var linesToCreate = new List<string>();
                foreach (var kv in rootUpdates)
                {
                    linesToCreate.Add($"{kv.Key} = {kv.Value}");
                }
                foreach (var sec in sectionUpdates)
                {
                    linesToCreate.Add(string.Empty);
                    linesToCreate.Add($"[{sec.Key}]");
                    foreach (var kv in sec.Value)
                    {
                        linesToCreate.Add($"{kv.Key} = {kv.Value}");
                    }
                }
                Directory.CreateDirectory(Path.GetDirectoryName(_settingsPath)!);
                File.WriteAllLines(_settingsPath, linesToCreate);
                return;
            }

            var allLines = File.ReadAllLines(_settingsPath).ToList();
            var updatedLines = new List<string>();
            var currentSection = string.Empty;

            var unhandledRootUpdates = new Dictionary<string, string>(rootUpdates, StringComparer.OrdinalIgnoreCase);
            var unhandledSectionUpdates = new Dictionary<string, Dictionary<string, string>>(StringComparer.OrdinalIgnoreCase);

            foreach (var sec in sectionUpdates)
            {
                unhandledSectionUpdates[sec.Key] = new Dictionary<string, string>(sec.Value, StringComparer.OrdinalIgnoreCase);
            }

            foreach (var line in allLines)
            {
                var trimmed = line.Trim();

                if (trimmed.StartsWith("[") && trimmed.EndsWith("]"))
                {
                    // Check if we need to flush any unhandled updates for the previous section before switching
                    if (string.IsNullOrEmpty(currentSection))
                    {
                        foreach (var kv in unhandledRootUpdates.ToList())
                        {
                            updatedLines.Add($"{kv.Key} = {kv.Value}");
                            unhandledRootUpdates.Remove(kv.Key);
                        }
                    }
                    else if (unhandledSectionUpdates.TryGetValue(currentSection, out var secDict) && secDict.Count > 0)
                    {
                        foreach (var kv in secDict.ToList())
                        {
                            updatedLines.Add($"{kv.Key} = {kv.Value}");
                            secDict.Remove(kv.Key);
                        }
                    }

                    currentSection = trimmed.Substring(1, trimmed.Length - 2).Trim();
                    updatedLines.Add(line);
                    continue;
                }

                if (!string.IsNullOrEmpty(trimmed) && !trimmed.StartsWith(";") && !trimmed.StartsWith("#"))
                {
                    var parts = trimmed.Split(new[] { '=' }, 2);
                    if (parts.Length == 2)
                    {
                        var key = parts[0].Trim();
                        // Preserve original indentation or spacing around '=' if possible, or reconstruct cleanly
                        var originalEqIndex = line.IndexOf('=');
                        var keyPart = originalEqIndex >= 0 ? line.Substring(0, originalEqIndex).TrimEnd() : key;

                        if (string.IsNullOrEmpty(currentSection))
                        {
                            if (unhandledRootUpdates.TryGetValue(key, out var newVal))
                            {
                                updatedLines.Add($"{keyPart} = {newVal}");
                                unhandledRootUpdates.Remove(key);
                                continue;
                            }
                        }
                        else
                        {
                            if (unhandledSectionUpdates.TryGetValue(currentSection, out var secDict) && secDict.TryGetValue(key, out var newVal))
                            {
                                updatedLines.Add($"{keyPart} = {newVal}");
                                secDict.Remove(key);
                                continue;
                            }
                        }
                    }
                }

                updatedLines.Add(line);
            }

            // Flush remaining unhandled root updates if we never hit a section or reached EOF
            if (string.IsNullOrEmpty(currentSection))
            {
                foreach (var kv in unhandledRootUpdates.ToList())
                {
                    updatedLines.Add($"{kv.Key} = {kv.Value}");
                    unhandledRootUpdates.Remove(kv.Key);
                }
            }

            // Flush remaining unhandled section updates at the end of the file
            foreach (var sec in unhandledSectionUpdates)
            {
                if (sec.Value.Count > 0)
                {
                    updatedLines.Add(string.Empty);
                    updatedLines.Add($"[{sec.Key}]");
                    foreach (var kv in sec.Value)
                    {
                        updatedLines.Add($"{kv.Key} = {kv.Value}");
                    }
                }
            }

            Directory.CreateDirectory(Path.GetDirectoryName(_settingsPath)!);
            File.WriteAllLines(_settingsPath, updatedLines);
        }

        private void CreateBackup()
        {
            if (!File.Exists(_settingsPath))
                return;

            Directory.CreateDirectory(_backupDir);
            var timestamp = DateTime.Now.ToString("yyyyMMdd-HHmmss");
            var backupFileName = $"settings.ini.bak_{timestamp}";
            var backupFilePath = Path.Combine(_backupDir, backupFileName);
            File.Copy(_settingsPath, backupFilePath, true);
        }
    }
}
