# Zeke - Code Hygiene Assistant

![VS Code Extension](https://img.shields.io/badge/VS%20Code-Extension-blue)
![Language](https://img.shields.io/badge/Language-TypeScript-blue)
![License](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-green)

**Zero tolerance for debugging artifacts and anti-patterns in your code.**

Zeke is a VS Code extension that provides real-time code hygiene enforcement using advanced AST analysis and anchor token systems. It prevents common debugging artifacts, enforces naming conventions, and maintains code quality with zero tolerance for violations.

## ✨ Features

### 🚨 Real-time Hygiene Analysis
- **Zero Tolerance Enforcement**: Detects and flags debugging artifacts instantly
- **Multi-language Support**: Rust, TypeScript, JavaScript, Python, and React
- **AST-Powered Detection**: Deep structural analysis beyond simple string matching
- **Anchor Token Integration**: Stable code references for documentation consistency

### 🔍 Pattern Detection
- **Forbidden Suffixes**: `_new`, `_old`, `_temp`, `_test`, `_debug`, `_tmp`, `_fixed`, `_backup`
- **Forbidden Prefixes**: `test_`, `debug_`, `tmp_`, `temp_`
- **Structural Anti-patterns**: Detects problematic code structures
- **Duplicate Logic Prevention**: Identifies redundant implementations

### 📊 Comprehensive Reporting
- **Real-time Status Bar**: Live violation count and system status
- **Detailed Reports**: Comprehensive analysis with performance metrics
- **VS Code Integration**: Native Problems panel integration
- **Markdown Reports**: Exportable documentation format

### ⚙️ Flexible Configuration
- **Workspace-specific Settings**: Tailor rules per project
- **Language-specific Rules**: Different enforcement levels per language
- **Exclude Patterns**: Skip analysis for specific files/directories
- **Performance Tuning**: Configurable caching and timeout settings

## 🚀 Installation

### Prerequisites
1. **Zeke LSP Server**: Install the main Zeke binary
   ```bash
   # Build from source
   git clone https://github.com/zeke-dev/zeke
   cd zeke
   cargo build --release
   
   # Or install from crates.io (when available)
   cargo install zeke
   ```

2. **VS Code**: Version 1.74.0 or higher

### Extension Installation
1. Open VS Code
2. Go to Extensions (Ctrl+Shift+X)
3. Search for "Zeke - Code Hygiene Assistant"
4. Click Install

Or install from VSIX:
```bash
code --install-extension zeke-hygiene-0.1.0.vsix
```

## 🔧 Configuration

### Basic Settings

```json
{
  "zeke.realTimeAnalysis": true,
  "zeke.strictMode": true,
  "zeke.showStatusBar": true,
  "zeke.enabledLanguages": ["rust", "typescript", "javascript", "python"]
}
```

### Advanced Configuration

#### Server Settings
```json
{
  "zeke.serverPath": "/custom/path/to/zeke",
  "zeke.maxFileSize": 1048576,
  "zeke.analysisTimeout": 5000
}
```

#### Pattern Detection
```json
{
  "zeke.patterns.forbiddenSuffixes": ["_new", "_old", "_temp", "_debug"],
  "zeke.patterns.forbiddenPrefixes": ["test_", "debug_", "tmp_"],
  "zeke.excludePatterns": ["**/node_modules/**", "**/target/**", "**/.git/**"]
}
```

#### Diagnostics
```json
{
  "zeke.diagnostics.severity": "warning",
  "zeke.diagnostics.showInProblems": true,
  "zeke.diagnostics.debounceMs": 500
}
```

#### Anchor Tokens
```json
{
  "zeke.anchor.validateTokens": true,
  "zeke.anchor.autoGenerate": false
}
```

#### Performance
```json
{
  "zeke.performance.enableCaching": true,
  "zeke.performance.cacheSize": 100
}
```

## 📖 Usage

### Command Palette Commands

- **`Zeke: Analyze Workspace`** - Scan entire workspace for violations
- **`Zeke: Analyze Current File`** - Analyze the currently open file
- **`Zeke: Toggle Real-time Analysis`** - Enable/disable live analysis
- **`Zeke: Show Hygiene Report`** - Generate comprehensive markdown report
- **`Zeke: Restart Server`** - Restart the Zeke LSP server
- **`Zeke: Clear All Diagnostics`** - Clear all hygiene violations

### Context Menu Integration

Right-click on any supported file in the Explorer or Editor to access:
- **Analyze Current File** - Quick analysis of the selected file

### Status Bar

The status bar shows:
- **Zeke: Ready** - System operational, no violations
- **Zeke: X issues** - Number of current violations
- **Zeke: Analyzing...** - Analysis in progress
- **Zeke: Error** - Server connection issues

Click the status bar to show the hygiene report.

## 🎯 Detected Violations

### Naming Violations
```typescript
// ❌ Forbidden suffixes
function getUserData_new() { ... }
const temp_value = 42;
let debug_flag = true;

// ✅ Clean names
function getUserData() { ... }
const userValue = 42;
let isEnabled = true;
```

### Structural Issues
```rust
// ❌ Debugging artifacts
fn test_something() { ... }
impl Debug for MyStruct { ... }

// ✅ Production code
fn validate_input() { ... }
impl Display for MyStruct { ... }
```

### Anti-patterns
```python
# ❌ Temporary implementations
def calculate_temp():
    # TODO: fix this later
    return 42

# ✅ Proper implementation
def calculate_result():
    """Calculate the final result."""
    return complex_calculation()
```

## 🔧 Troubleshooting

### Common Issues

#### Server Not Found
```
Error: Zeke LSP server not found
```
**Solution**: Ensure Zeke is installed and available in PATH, or set `zeke.serverPath` in settings.

#### High CPU Usage
```
Warning: Zeke: High load
```
**Solution**: 
- Increase `zeke.diagnostics.debounceMs`
- Add more patterns to `zeke.excludePatterns`
- Reduce `zeke.performance.cacheSize`

#### False Positives
**Solution**:
- Adjust `zeke.patterns.forbiddenSuffixes` and `zeke.patterns.forbiddenPrefixes`
- Use workspace-specific settings for different projects
- Set `zeke.strictMode: false` for legacy codebases

### Debugging

Enable debug logging:
```json
{
  "zeke.logLevel": "debug"
}
```

Check the output panel: **View > Output > Zeke Hygiene**

## 🏗️ Architecture

### Components

1. **LSP Client**: VS Code extension communicating with Zeke LSP server
2. **Diagnostic Provider**: Real-time violation detection and reporting
3. **Configuration Manager**: Settings synchronization and validation
4. **Status Integration**: Native VS Code UI integration

### Communication Flow

```
VS Code Editor → Extension → LSP Client → Zeke Server → AST Analysis → Violations → Diagnostics → Problems Panel
```

## 🤝 Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Add tests if applicable
5. Submit a pull request

### Development Setup

```bash
# Clone the repository
git clone https://github.com/zeke-dev/zeke
cd zeke/vscode-extension

# Install dependencies
npm install

# Build the extension
npm run compile

# Watch for changes
npm run watch
```

### Testing

```bash
# Open in VS Code for testing
code .

# Press F5 to launch Extension Development Host
# Test the extension in the new VS Code instance
```

## 📄 License

This project is licensed under either of

- Apache License, Version 2.0, ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.

## 🔗 Links

- [Main Repository](https://github.com/zeke-dev/zeke)
- [Documentation](https://zeke-dev.github.io/zeke)
- [Issue Tracker](https://github.com/zeke-dev/zeke/issues)
- [Changelog](CHANGELOG.md)

---

**Zeke: Documentation-first development with zero tolerance for hygiene violations.**