# Changelog

All notable changes to the Zeke - Code Hygiene Assistant extension will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2025-01-21

### Added
- Initial release of Zeke VS Code Extension
- Real-time code hygiene analysis for Rust, TypeScript, JavaScript, and Python
- LSP client integration with Zeke server
- Comprehensive diagnostic collection and problem panel integration
- Interactive webview for detailed hygiene reports
- Status bar integration with live violation count
- Command palette integration with full command set:
  - Analyze Workspace
  - Analyze Current File
  - Toggle Real-time Analysis
  - Show Hygiene Report
  - Restart Server
  - Clear Diagnostics
- Context menu integration for supported file types
- Comprehensive configuration system with 20+ settings
- Pattern detection for forbidden naming conventions
- Anchor token validation support
- Performance monitoring and caching controls
- Multi-language support with configurable language enablement
- Zero tolerance enforcement mode for strict hygiene compliance

### Features
- **AST-Powered Analysis**: Deep structural code analysis beyond string matching
- **Real-time Feedback**: Sub-second violation detection while typing
- **Documentation Integration**: Anchor token system for stable code references
- **Comprehensive Reporting**: Beautiful webview reports with performance metrics
- **Flexible Configuration**: Workspace and resource-scoped settings
- **VS Code Integration**: Native Problems panel, status bar, and command palette
- **Multi-language Support**: Rust, TypeScript, JavaScript, Python, React
- **Performance Optimized**: Configurable caching and debouncing

### Configuration
- Server path detection and custom configuration
- File size and timeout limits
- Exclude patterns for directories and files
- Language-specific enablement
- Diagnostic severity and display options
- Pattern detection customization
- Anchor token validation settings
- Performance tuning parameters

### Technical Details
- Built with TypeScript and VS Code Extension API
- Language Server Protocol (LSP) client integration
- Real-time diagnostic collection and synchronization
- Webview panel with VS Code theme integration
- Comprehensive error handling and logging
- Configuration watching and dynamic updates

### Requirements
- VS Code 1.74.0 or higher
- Zeke LSP server installed and accessible
- Supported programming languages: Rust, TypeScript, JavaScript, Python

---

For more information, see the [README](README.md) and [project documentation](https://github.com/zeke-dev/zeke).