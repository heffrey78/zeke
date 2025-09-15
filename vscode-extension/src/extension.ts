/**
 * Zeke VS Code Extension - Real-time Code Hygiene Assistant
 * 
 * Provides real-time hygiene feedback using Zeke's LSP server with comprehensive
 * pattern detection, AST analysis, and anchor token integration for stable references.
 */

import * as vscode from 'vscode';
import {
    LanguageClient,
    LanguageClientOptions,
    ServerOptions,
    TransportKind,
    RevealOutputChannelOn,
} from 'vscode-languageclient/node';
import * as path from 'path';
import * as fs from 'fs';

// Global extension state
let client: LanguageClient | undefined;
let statusBarItem: vscode.StatusBarItem;
let outputChannel: vscode.OutputChannel;
let diagnosticCollection: vscode.DiagnosticCollection;

// Zeke configuration interface
interface ZekeConfig {
    realTimeAnalysis: boolean;
    serverPath: string;
    maxFileSize: number;
    analysisTimeout: number;
    strictMode: boolean;
    excludePatterns: string[];
    enabledLanguages: string[];
    showStatusBar: boolean;
    logLevel: string;
}

// LSP notification parameter interfaces
interface HygieneViolationParams {
    uri: string;
    message?: string;
    file?: string;
    severity?: string;
    violationCount?: number;
    violations: Array<{
        severity: string;
        message: string;
        line: number;
        column: number;
        rule: string;
    }>;
}

interface AnalysisCompleteParams {
    uri: string;
    violationCount: number;
    fileCount?: number;
    analysisTime: number;
}

interface ServerStatusParams {
    status: 'ready' | 'analyzing' | 'error' | 'idle';
    message?: string;
    load?: number;
}

interface DiagnosticsParams {
    uri: string;
    diagnostics: Array<{
        severity: number;
        message: string;
        range: {
            start: { line: number; character: number };
            end: { line: number; character: number };
        };
        source: string;
        code?: string | number;
        tags?: vscode.DiagnosticTag[];
    }>;
}

interface HygieneReport {
    summary: {
        totalViolations: number;
        criticalViolations: number;
        filesAnalyzed: number;
    };
    totalViolations?: number;
    totalFiles?: number;
    languages?: string[];
    analysisTime?: number;
    cacheHitRate?: number;
    memoryUsage?: number;
    recentViolations: Array<{
        rule: string;
        message: string;
        file: string;
        line: number;
        severity: string;
        pattern?: string;
    }>;
}

interface WebviewMessage {
    command: string;
    [key: string]: unknown;
}

/**
 * Extension activation entry point
 */
export async function activate(context: vscode.ExtensionContext): Promise<void> {
    outputChannel = vscode.window.createOutputChannel('Zeke Hygiene');
    diagnosticCollection = vscode.languages.createDiagnosticCollection('zeke-hygiene');
    context.subscriptions.push(diagnosticCollection);
    
    logInfo('🚀 Activating Zeke Hygiene extension...');
    
    try {
        // Initialize status bar
        await initializeStatusBar(context);
        
        // Start LSP server
        await startLanguageServer(context);
        
        // Register commands
        registerCommands(context);
        
        // Setup configuration watchers
        setupConfigurationWatchers(context);
        
        // Setup error boundaries and recovery mechanisms
        setupErrorHandling(context);
        
        logInfo('✅ Zeke Hygiene extension activated successfully');
        updateStatusBar('ready', 'Zeke: Ready');
        
    } catch (error) {
        const errorMessage = `❌ Failed to activate Zeke extension: ${error}`;
        logError(errorMessage);
        vscode.window.showErrorMessage(errorMessage);
        updateStatusBar('error', 'Zeke: Error');
    }
}

/**
 * Extension deactivation
 */
export async function deactivate(): Promise<void> {
    logInfo('🔄 Deactivating Zeke extension...');
    
    try {
        // Stop LSP client with timeout
        if (client) {
            const stopPromise = client.stop();
            const timeoutPromise = new Promise<void>((resolve) => {
                setTimeout(() => resolve(), 5000); // 5 second timeout
            });
            
            await Promise.race([stopPromise, timeoutPromise]);
            client = undefined;
        }
        
        // Clean up UI components
        if (statusBarItem) {
            statusBarItem.dispose();
            statusBarItem = undefined!;
        }
        
        if (diagnosticCollection) {
            diagnosticCollection.dispose();
            diagnosticCollection = undefined!;
        }
        
        if (outputChannel) {
            outputChannel.dispose();
            outputChannel = undefined!;
        }
        
        logInfo('✅ Zeke extension deactivated');
    } catch (error: unknown) {
        // Don't throw during deactivation - just log
        console.error('Error during extension deactivation:', error instanceof Error ? error.message : String(error));
    }
}

/**
 * Initialize status bar item
 */
async function initializeStatusBar(context: vscode.ExtensionContext): Promise<void> {
    statusBarItem = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Right, 100);
    statusBarItem.command = 'zeke.showHygieneReport';
    statusBarItem.tooltip = 'Click to show Zeke hygiene report';
    
    context.subscriptions.push(statusBarItem);
    
    const config = getZekeConfig();
    if (config.showStatusBar) {
        statusBarItem.show();
    }
}

/**
 * Start the Zeke Language Server
 */
async function startLanguageServer(context: vscode.ExtensionContext): Promise<void> {
    const config = getZekeConfig();
    
    // Find Zeke LSP server executable
    const serverPath = await findZekeServer(config.serverPath);
    if (!serverPath) {
        throw new Error('Zeke LSP server not found. Please install Zeke or configure serverPath.');
    }
    
    logInfo(`📡 Starting Zeke LSP server: ${serverPath}`);
    updateStatusBar('starting', 'Zeke: Starting...');
    
    // Configure server options
    const serverOptions: ServerOptions = {
        run: {
            command: serverPath,
            args: [],
            transport: TransportKind.stdio,
        },
        debug: {
            command: serverPath,
            args: ['--debug'],
            transport: TransportKind.stdio,
        }
    };
    
    // Configure client options
    const clientOptions: LanguageClientOptions = {
        documentSelector: [
            { scheme: 'file', language: 'rust' },
            { scheme: 'file', language: 'typescript' },
            { scheme: 'file', language: 'javascript' },
            { scheme: 'file', language: 'python' },
            { scheme: 'file', language: 'typescriptreact' },
            { scheme: 'file', language: 'javascriptreact' },
        ],
        synchronize: {
            fileEvents: [
                vscode.workspace.createFileSystemWatcher('**/*.rs'),
                vscode.workspace.createFileSystemWatcher('**/*.ts'),
                vscode.workspace.createFileSystemWatcher('**/*.js'),
                vscode.workspace.createFileSystemWatcher('**/*.py'),
                vscode.workspace.createFileSystemWatcher('**/Cargo.toml'),
                vscode.workspace.createFileSystemWatcher('**/package.json'),
                vscode.workspace.createFileSystemWatcher('**/tsconfig.json'),
                vscode.workspace.createFileSystemWatcher('**/pyproject.toml'),
            ]
        },
        outputChannel: outputChannel,
        revealOutputChannelOn: RevealOutputChannelOn.Info,
        initializationOptions: {
            realTimeAnalysis: config.realTimeAnalysis,
            strictMode: config.strictMode,
            maxFileSize: config.maxFileSize,
            analysisTimeout: config.analysisTimeout,
            excludePatterns: config.excludePatterns,
            enabledLanguages: config.enabledLanguages,
            logLevel: config.logLevel,
        }
    };
    
    // Create and start the language client
    client = new LanguageClient('zeke', 'Zeke Hygiene Server', serverOptions, clientOptions);
    
    // Setup client notifications
    client.onNotification('zeke/hygieneViolation', (params: HygieneViolationParams) => {
        handleHygieneViolation(params);
    });
    
    client.onNotification('zeke/analysisComplete', (params: AnalysisCompleteParams) => {
        handleAnalysisComplete(params);
    });
    
    client.onNotification('zeke/serverStatus', (params: ServerStatusParams) => {
        handleServerStatus(params);
    });
    
    client.onNotification('zeke/diagnostics', (params: DiagnosticsParams) => {
        handleDiagnosticsNotification(params);
    });
    
    client.onDidChangeState((event) => {
        logInfo(`🔄 LSP client state changed: ${event.newState}`);
        switch (event.newState) {
            case 1: // Starting
                updateStatusBar('starting', 'Zeke: Starting...');
                break;
            case 2: // Running
                updateStatusBar('ready', 'Zeke: Running');
                break;
            case 3: // Stopped
                updateStatusBar('error', 'Zeke: Stopped');
                break;
        }
    });
    
    // Start the client
    try {
        await client.start();
        context.subscriptions.push(client);
        
        logInfo('🎯 Zeke LSP server is ready');
        updateStatusBar('ready', 'Zeke: Ready');
    } catch (error: unknown) {
        logError(`Failed to start LSP client: ${error}`);
        updateStatusBar('error', 'Zeke: Error');
        throw error;
    }
}

/**
 * Register VS Code commands
 */
function registerCommands(context: vscode.ExtensionContext): void {
    // Analyze workspace command
    const analyzeWorkspaceCmd = vscode.commands.registerCommand('zeke.analyzeWorkspace', async () => {
        if (!client) {
            vscode.window.showWarningMessage('Zeke server is not running');
            return;
        }
        
        try {
            updateStatusBar('analyzing', 'Zeke: Analyzing workspace...');
            logInfo('🔍 Starting workspace analysis');
            
            await Promise.race([
                client.sendRequest('zeke/analyzeWorkspace'),
                new Promise((_, reject) => 
                    setTimeout(() => reject(new Error('Workspace analysis timeout')), 30000)
                )
            ]);
            
            vscode.window.showInformationMessage('Workspace analysis completed');
            logInfo('✅ Workspace analysis completed');
        } catch (error: unknown) {
            const userMessage = 'Workspace analysis failed. Check the output panel for details.';
            const logMessage = `Workspace analysis failed: ${error instanceof Error ? error.message : String(error)}`;
            vscode.window.showErrorMessage(userMessage);
            logError(logMessage);
            updateStatusBar('error', 'Zeke: Error');
        }
    });
    
    // Analyze current file command
    const analyzeCurrentFileCmd = vscode.commands.registerCommand('zeke.analyzeCurrentFile', async () => {
        const activeEditor = vscode.window.activeTextEditor;
        if (!activeEditor || !client) {
            vscode.window.showWarningMessage('No active editor or Zeke server not running');
            return;
        }
        
        try {
            const document = activeEditor.document;
            updateStatusBar('analyzing', 'Zeke: Analyzing file...');
            logInfo(`🔍 Analyzing file: ${document.fileName}`);
            
            await Promise.race([
                client.sendRequest('zeke/analyzeFile', { uri: document.uri.toString() }),
                new Promise((_, reject) => 
                    setTimeout(() => reject(new Error('File analysis timeout')), 15000)
                )
            ]);
            
            vscode.window.showInformationMessage(`Analysis completed for ${path.basename(document.fileName)}`);
            logInfo('✅ File analysis completed');
        } catch (error: unknown) {
            const userMessage = 'File analysis failed. Check the output panel for details.';
            const logMessage = `File analysis failed: ${error instanceof Error ? error.message : String(error)}`;
            vscode.window.showErrorMessage(userMessage);
            logError(logMessage);
            updateStatusBar('error', 'Zeke: Error');
        }
    });
    
    // Toggle real-time analysis command
    const toggleRealTimeCmd = vscode.commands.registerCommand('zeke.toggleRealTimeAnalysis', async () => {
        const config = vscode.workspace.getConfiguration('zeke');
        const currentValue = config.get<boolean>('realTimeAnalysis', true);
        
        await config.update('realTimeAnalysis', !currentValue, vscode.ConfigurationTarget.Workspace);
        
        const status = !currentValue ? 'enabled' : 'disabled';
        vscode.window.showInformationMessage(`Real-time analysis ${status}`);
        logInfo(`🔄 Real-time analysis ${status}`);
        
        if (client) {
            client.sendNotification('zeke/configurationChanged', {
                realTimeAnalysis: !currentValue
            });
        }
    });
    
    // Show hygiene report command
    const showReportCmd = vscode.commands.registerCommand('zeke.showHygieneReport', async () => {
        if (!client) {
            vscode.window.showWarningMessage('Zeke server is not running');
            return;
        }
        
        try {
            logInfo('📊 Requesting hygiene report');
            
            // Add timeout to prevent hanging requests
            const report = await Promise.race([
                client.sendRequest('zeke/getHygieneReport'),
                new Promise((_, reject) => 
                    setTimeout(() => reject(new Error('Hygiene report request timeout')), 10000)
                )
            ]);
            
            // Generate nonce for CSP
            const nonce = generateNonce();
            
            // Create webview panel for report with secure configuration
            const panel = vscode.window.createWebviewPanel(
                'zekeHygieneReport',
                'Zeke Hygiene Report',
                vscode.ViewColumn.One,
                {
                    enableScripts: true,
                    retainContextWhenHidden: true,
                    localResourceRoots: [vscode.Uri.joinPath(context.extensionUri, 'media')]
                }
            );
            
            panel.webview.html = getHygieneReportWebview(report as HygieneReport, nonce);
            
            // Handle panel messages with validation
            panel.webview.onDidReceiveMessage((message: unknown) => {
                // Validate message structure
                const webviewMessage = message as WebviewMessage;
                if (!webviewMessage || typeof webviewMessage.command !== 'string') {
                    logError('Invalid webview message received');
                    return;
                }
                
                // Whitelist allowed commands
                const allowedCommands = ['analyzeFile', 'analyzeWorkspace', 'clearDiagnostics'];
                if (!allowedCommands.includes(webviewMessage.command)) {
                    logError(`Unauthorized webview command: ${webviewMessage.command}`);
                    return;
                }

                switch (webviewMessage.command) {
                    case 'analyzeFile':
                        vscode.commands.executeCommand('zeke.analyzeCurrentFile');
                        break;
                    case 'analyzeWorkspace':
                        vscode.commands.executeCommand('zeke.analyzeWorkspace');
                        break;
                    case 'clearDiagnostics':
                        vscode.commands.executeCommand('zeke.clearDiagnostics');
                        break;
                }
            });
        } catch (error: unknown) {
            const userMessage = 'Failed to generate hygiene report. Check the output panel for details.';
            const logMessage = `Failed to get hygiene report: ${error instanceof Error ? error.message : String(error)}`;
            vscode.window.showErrorMessage(userMessage);
            logError(logMessage);
            updateStatusBar('error', 'Zeke: Error');
        }
    });
    
    // Restart server command
    const restartServerCmd = vscode.commands.registerCommand('zeke.restartServer', async () => {
        try {
            logInfo('🔄 Restarting Zeke server...');
            updateStatusBar('restarting', 'Zeke: Restarting...');
            
            if (client) {
                await client.stop();
            }
            
            await startLanguageServer(context);
            
            vscode.window.showInformationMessage('Zeke server restarted successfully');
            logInfo('✅ Server restarted successfully');
        } catch (error) {
            const errorMsg = `Failed to restart server: ${error}`;
            vscode.window.showErrorMessage(errorMsg);
            logError(errorMsg);
            updateStatusBar('error', 'Zeke: Error');
        }
    });
    
    // Clear diagnostics command
    const clearDiagnosticsCmd = vscode.commands.registerCommand('zeke.clearDiagnostics', () => {
        diagnosticCollection.clear();
        logInfo('🧹 Cleared all hygiene diagnostics');
        vscode.window.showInformationMessage('Cleared all hygiene diagnostics');
        updateStatusBar('ready', 'Zeke: Ready');
    });
    
    // Register all commands
    context.subscriptions.push(
        analyzeWorkspaceCmd,
        analyzeCurrentFileCmd,
        toggleRealTimeCmd,
        showReportCmd,
        restartServerCmd,
        clearDiagnosticsCmd
    );
}

/**
 * Setup configuration watchers
 */
function setupConfigurationWatchers(context: vscode.ExtensionContext): void {
    const configWatcher = vscode.workspace.onDidChangeConfiguration(async (event) => {
        if (!event.affectsConfiguration('zeke')) {
            return;
        }
        
        logInfo('⚙️ Zeke configuration changed, updating...');
        
        const config = getZekeConfig();
        
        // Update status bar visibility
        if (config.showStatusBar) {
            statusBarItem.show();
        } else {
            statusBarItem.hide();
        }
        
        // Notify server of configuration changes
        if (client) {
            client.sendNotification('zeke/configurationChanged', config);
        }
        
        // Restart server if critical settings changed
        if (event.affectsConfiguration('zeke.serverPath') || 
            event.affectsConfiguration('zeke.enabledLanguages')) {
            logInfo('🔄 Critical settings changed, restarting server...');
            vscode.commands.executeCommand('zeke.restartServer');
        }
    });
    
    context.subscriptions.push(configWatcher);
}

/**
 * Setup comprehensive error handling and recovery mechanisms
 */
function setupErrorHandling(context: vscode.ExtensionContext): void {
    // Handle unhandled promise rejections
    process.on('unhandledRejection', (reason: unknown) => {
        logError(`Unhandled promise rejection: ${reason instanceof Error ? reason.message : String(reason)}`);
        updateStatusBar('warning', 'Zeke: Warning');
    });
    
    // Monitor LSP client health
    if (client) {
        // Set up periodic health check
        const healthCheckInterval = setInterval(() => {
            if (client && client.state === 2) { // Running state
                // Ping server to check health
                const timeoutPromise = new Promise<void>((_, reject) => {
                    setTimeout(() => reject(new Error('Health check timeout')), 5000);
                });
                
                Promise.race([
                    client.sendRequest('$/ping', {}),
                    timeoutPromise
                ]).catch(() => {
                    logError('LSP server health check failed');
                    updateStatusBar('error', 'Zeke: Unhealthy');
                    
                    // Attempt automatic recovery
                    vscode.window.showWarningMessage(
                        'Zeke server appears unhealthy. Restart?',
                        'Restart Server'
                    ).then(selection => {
                        if (selection === 'Restart Server') {
                            vscode.commands.executeCommand('zeke.restartServer');
                        }
                    });
                });
            }
        }, 60000); // Check every minute
        
        // Clean up interval on deactivation
        context.subscriptions.push({
            dispose: () => clearInterval(healthCheckInterval)
        });
    }
    
    // Log extension startup
    logInfo('✅ Error handling and monitoring configured');
}

/**
 * Handle hygiene violation notifications from server
 */
function handleHygieneViolation(params: HygieneViolationParams): void {
    logInfo(`⚠️ Hygiene violation: ${params.message} in ${params.file}`);
    
    // Show warning for critical violations in strict mode
    const config = getZekeConfig();
    if (config.strictMode && params.severity === 'error') {
        vscode.window.showWarningMessage(
            `Zeke: ${params.message}`,
            'Show Details'
        ).then(selection => {
            if (selection === 'Show Details') {
                vscode.commands.executeCommand('zeke.showHygieneReport');
            }
        });
    }
    
    updateStatusBar('warning', `Zeke: ${params.violationCount} issues`);
}

/**
 * Handle analysis complete notifications from server
 */
function handleAnalysisComplete(params: AnalysisCompleteParams): void {
    logInfo(`✅ Analysis complete: ${params.fileCount} files, ${params.violationCount} issues`);
    
    const status = params.violationCount > 0 
        ? `Zeke: ${params.violationCount} issues`
        : 'Zeke: Clean';
    const color = params.violationCount > 0 ? 'warning' : 'ready';
    
    updateStatusBar(color, status);
}

/**
 * Handle server status notifications
 */
function handleServerStatus(params: ServerStatusParams): void {
    logInfo(`📊 Server status: ${params.status} - Load: ${params.load ?? 0}%`);

    if ((params.load ?? 0) > 80) {
        updateStatusBar('warning', 'Zeke: High load');
    }
}

/**
 * Handle diagnostic notifications from server
 */
function handleDiagnosticsNotification(params: DiagnosticsParams): void {
    if (!params.uri || !params.diagnostics) {
        return;
    }
    
    const uri = vscode.Uri.parse(params.uri);
    const diagnostics: vscode.Diagnostic[] = params.diagnostics.map((diag) => {
        const range = new vscode.Range(
            new vscode.Position(diag.range.start.line, diag.range.start.character),
            new vscode.Position(diag.range.end.line, diag.range.end.character)
        );
        
        const diagnostic = new vscode.Diagnostic(range, diag.message, diag.severity as vscode.DiagnosticSeverity);
        diagnostic.source = 'zeke-hygiene';
        diagnostic.code = diag.code || 'hygiene-violation';

        if (diag.tags) {
            diagnostic.tags = diag.tags;
        }
        
        return diagnostic;
    });
    
    diagnosticCollection.set(uri, diagnostics);
    logInfo(`🔍 Updated diagnostics for ${uri.fsPath}: ${diagnostics.length} issues`);
}

/**
 * Convert server severity to VS Code diagnostic severity
 */
function getSeverity(severity: string): vscode.DiagnosticSeverity {
    switch (severity?.toLowerCase()) {
        case 'error': return vscode.DiagnosticSeverity.Error;
        case 'warning': return vscode.DiagnosticSeverity.Warning;
        case 'info': return vscode.DiagnosticSeverity.Information;
        case 'hint': return vscode.DiagnosticSeverity.Hint;
        default: return vscode.DiagnosticSeverity.Warning;
    }
}

/**
 * Find Zeke server executable
 */
async function findZekeServer(configuredPath: string): Promise<string | null> {
    // Validate and use configured path if provided
    if (configuredPath && await isValidExecutable(configuredPath)) {
        return configuredPath;
    }
    
    // Get workspace root safely
    const workspaceRoot = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
    const homeDir = process.env.HOME || process.env.USERPROFILE;
    
    // Try common installation locations with safe path construction
    const commonPaths = [
        workspaceRoot ? path.resolve(workspaceRoot, 'target', 'debug', 'zeke-lsp') : null,
        workspaceRoot ? path.resolve(workspaceRoot, 'target', 'release', 'zeke-lsp') : null,
        'zeke-lsp', // In PATH - will be resolved by shell
        homeDir ? path.resolve(homeDir, '.cargo', 'bin', 'zeke-lsp') : null,
        '/usr/local/bin/zeke-lsp',
    ].filter(Boolean) as string[];
    
    for (const testPath of commonPaths) {
        try {
            if (await isValidExecutable(testPath)) {
                return testPath;
            }
        } catch (error) {
            // Continue searching - log but don't expose error details
            logInfo(`Skipping invalid path during server search: ${path.basename(testPath)}`);
        }
    }
    
    return null;
}

/**
 * Validate that a path points to a valid executable
 */
async function isValidExecutable(filePath: string): Promise<boolean> {
    try {
        // Resolve and normalize path to prevent traversal
        const resolvedPath = path.resolve(filePath);
        
        // Check if file exists and is accessible
        const stats = await fs.promises.stat(resolvedPath);
        
        // Must be a regular file
        if (!stats.isFile()) {
            return false;
        }
        
        // Check if file is executable (Unix-like systems)
        if (process.platform !== 'win32') {
            const mode = stats.mode;
            const isExecutable = (mode & 0o111) !== 0;
            if (!isExecutable) {
                return false;
            }
        }
        
        // Additional validation: check file size is reasonable (not empty, not too large)
        if (stats.size === 0 || stats.size > 200 * 1024 * 1024) { // 200MB max
            return false;
        }
        
        return true;
    } catch (error) {
        return false;
    }
}

/**
 * Get current Zeke configuration
 */
function getZekeConfig(): ZekeConfig {
    const config = vscode.workspace.getConfiguration('zeke');
    
    // Validate and sanitize configuration values
    const maxFileSize = validateNumeric(config.get('maxFileSize', 1048576), 1024, 10485760);
    const analysisTimeout = validateNumeric(config.get('analysisTimeout', 5000), 1000, 30000);
    const enabledLanguages = validateStringArray(
        config.get('enabledLanguages', ['rust', 'typescript', 'javascript', 'python']),
        ['rust', 'typescript', 'javascript', 'python', 'typescriptreact', 'javascriptreact']
    );
    const excludePatterns = validateStringArray(
        config.get('excludePatterns', ['**/node_modules/**', '**/target/**', '**/.git/**']),
        []
    );
    const logLevel = validateLogLevel(config.get('logLevel', 'info'));
    
    return {
        realTimeAnalysis: Boolean(config.get('realTimeAnalysis', true)),
        serverPath: sanitizeString(config.get('serverPath', '')),
        maxFileSize,
        analysisTimeout,
        strictMode: Boolean(config.get('strictMode', true)),
        excludePatterns,
        enabledLanguages,
        showStatusBar: Boolean(config.get('showStatusBar', true)),
        logLevel,
    };
}

/**
 * Validate numeric configuration values within bounds
 */
function validateNumeric(value: unknown, min: number, max: number): number {
    const num = typeof value === 'number' ? value : parseInt(String(value), 10);
    if (isNaN(num)) {
        return Math.floor((min + max) / 2); // Return middle value as fallback
    }
    return Math.max(min, Math.min(max, num));
}

/**
 * Validate string array configuration values
 */
function validateStringArray(value: unknown, allowedValues: string[]): string[] {
    if (!Array.isArray(value)) {
        return [];
    }
    
    return value
        .filter(item => typeof item === 'string' && item.length > 0)
        .filter(item => allowedValues.length === 0 || allowedValues.includes(item))
        .slice(0, 20); // Limit array size
}

/**
 * Validate log level configuration
 */
function validateLogLevel(value: unknown): string {
    const validLevels = ['error', 'warn', 'info', 'debug'];
    const level = String(value).toLowerCase();
    return validLevels.includes(level) ? level : 'info';
}

/**
 * Sanitize string configuration values
 */
function sanitizeString(value: unknown): string {
    const str = String(value || '');
    // Basic sanitization - remove null bytes and limit length
    return str.replace(/\0/g, '').slice(0, 1000);
}

/**
 * Update status bar with current state
 */
function updateStatusBar(state: 'ready' | 'analyzing' | 'warning' | 'error' | 'starting' | 'restarting', text: string): void {
    if (!statusBarItem) {
        return;
    }
    
    statusBarItem.text = text;
    
    // Set status bar colors based on state
    switch (state) {
        case 'ready':
            statusBarItem.backgroundColor = undefined;
            statusBarItem.color = '#00ff00';
            break;
        case 'analyzing':
            statusBarItem.backgroundColor = undefined; 
            statusBarItem.color = '#ffff00';
            break;
        case 'warning':
            statusBarItem.backgroundColor = new vscode.ThemeColor('statusBarItem.warningBackground');
            statusBarItem.color = undefined;
            break;
        case 'error':
            statusBarItem.backgroundColor = new vscode.ThemeColor('statusBarItem.errorBackground');
            statusBarItem.color = undefined;
            break;
        case 'starting':
        case 'restarting':
            statusBarItem.backgroundColor = undefined;
            statusBarItem.color = '#888888';
            break;
    }
}


/**
 * Generate cryptographic nonce for Content Security Policy
 */
function generateNonce(): string {
    const chars = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789';
    let result = '';
    for (let i = 0; i < 32; i++) {
        result += chars.charAt(Math.floor(Math.random() * chars.length));
    }
    return result;
}

/**
 * Generate HTML for hygiene report webview
 */
function getHygieneReportWebview(report: HygieneReport, nonce: string): string {
    const timestamp = new Date().toLocaleString();
    const violationCount = report.totalViolations || 0;
    const fileCount = report.totalFiles || 0;
    const languages = (report.languages || []).join(', ');
    
    return `<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-${nonce}'; img-src data: https:;">
    <title>Zeke Hygiene Report</title>
    <style>
        body {
            font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', 'Roboto', sans-serif;
            line-height: 1.6;
            color: var(--vscode-foreground);
            background: var(--vscode-editor-background);
            margin: 0;
            padding: 20px;
        }
        .header {
            display: flex;
            justify-content: space-between;
            align-items: center;
            margin-bottom: 30px;
            padding-bottom: 20px;
            border-bottom: 1px solid var(--vscode-panel-border);
        }
        .title {
            font-size: 28px;
            font-weight: 600;
            margin: 0;
            color: var(--vscode-foreground);
        }
        .timestamp {
            color: var(--vscode-descriptionForeground);
            font-size: 14px;
        }
        .summary-grid {
            display: grid;
            grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
            gap: 20px;
            margin-bottom: 30px;
        }
        .summary-card {
            background: var(--vscode-editor-inactiveSelectionBackground);
            border: 1px solid var(--vscode-panel-border);
            border-radius: 8px;
            padding: 20px;
            text-align: center;
        }
        .summary-value {
            font-size: 32px;
            font-weight: bold;
            margin-bottom: 8px;
            color: ${violationCount > 0 ? 'var(--vscode-errorForeground)' : 'var(--vscode-terminal-ansiGreen)'};
        }
        .summary-label {
            color: var(--vscode-descriptionForeground);
            font-size: 14px;
            text-transform: uppercase;
            letter-spacing: 0.5px;
        }
        .section {
            margin-bottom: 30px;
        }
        .section-title {
            font-size: 20px;
            font-weight: 600;
            margin-bottom: 15px;
            color: var(--vscode-foreground);
        }
        .violation-item {
            background: var(--vscode-editor-inactiveSelectionBackground);
            border-left: 4px solid var(--vscode-errorForeground);
            margin-bottom: 15px;
            padding: 15px;
            border-radius: 0 8px 8px 0;
        }
        .violation-header {
            display: flex;
            justify-content: space-between;
            align-items: center;
            margin-bottom: 10px;
        }
        .violation-file {
            font-weight: 600;
            color: var(--vscode-foreground);
        }
        .violation-severity {
            padding: 4px 8px;
            border-radius: 4px;
            font-size: 12px;
            font-weight: 600;
            text-transform: uppercase;
        }
        .severity-error {
            background: var(--vscode-errorForeground);
            color: var(--vscode-editor-background);
        }
        .severity-warning {
            background: var(--vscode-warningForeground);
            color: var(--vscode-editor-background);
        }
        .violation-message {
            color: var(--vscode-foreground);
            margin-bottom: 5px;
        }
        .violation-rule {
            color: var(--vscode-descriptionForeground);
            font-size: 12px;
        }
        .actions {
            margin-top: 30px;
            display: flex;
            gap: 10px;
            flex-wrap: wrap;
        }
        .btn {
            background: var(--vscode-button-background);
            color: var(--vscode-button-foreground);
            border: none;
            border-radius: 4px;
            padding: 10px 20px;
            cursor: pointer;
            font-size: 14px;
            font-weight: 500;
        }
        .btn:hover {
            background: var(--vscode-button-hoverBackground);
        }
        .btn-secondary {
            background: var(--vscode-button-secondaryBackground);
            color: var(--vscode-button-secondaryForeground);
        }
        .btn-secondary:hover {
            background: var(--vscode-button-secondaryHoverBackground);
        }
        .performance-metrics {
            background: var(--vscode-editor-inactiveSelectionBackground);
            border: 1px solid var(--vscode-panel-border);
            border-radius: 8px;
            padding: 20px;
        }
        .metrics-grid {
            display: grid;
            grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
            gap: 20px;
        }
        .metric {
            text-align: center;
        }
        .metric-value {
            font-size: 20px;
            font-weight: bold;
            color: var(--vscode-foreground);
        }
        .metric-label {
            font-size: 12px;
            color: var(--vscode-descriptionForeground);
            margin-top: 4px;
        }
        .empty-state {
            text-align: center;
            padding: 40px;
            color: var(--vscode-descriptionForeground);
        }
        .empty-state-icon {
            font-size: 48px;
            margin-bottom: 20px;
            color: var(--vscode-terminal-ansiGreen);
        }
    </style>
</head>
<body>
    <div class="header">
        <h1 class="title">🛡️ Zeke Hygiene Report</h1>
        <div class="timestamp">Generated: ${timestamp}</div>
    </div>

    <div class="summary-grid">
        <div class="summary-card">
            <div class="summary-value">${fileCount}</div>
            <div class="summary-label">Files Analyzed</div>
        </div>
        <div class="summary-card">
            <div class="summary-value">${violationCount}</div>
            <div class="summary-label">Total Violations</div>
        </div>
        <div class="summary-card">
            <div class="summary-value">${report.analysisTime || 0}ms</div>
            <div class="summary-label">Analysis Time</div>
        </div>
        <div class="summary-card">
            <div class="summary-value">${report.cacheHitRate || 0}%</div>
            <div class="summary-label">Cache Hit Rate</div>
        </div>
    </div>

    ${violationCount > 0 ? `
    <div class="section">
        <h2 class="section-title">Recent Violations</h2>
        ${(report.recentViolations || []).map((v) => `
            <div class="violation-item">
                <div class="violation-header">
                    <div class="violation-file">${v.file}:${v.line || 0}</div>
                    <div class="violation-severity ${v.severity === 'error' ? 'severity-error' : 'severity-warning'}">
                        ${v.severity || 'warning'}
                    </div>
                </div>
                <div class="violation-message">${v.message}</div>
                <div class="violation-rule">Rule: ${v.rule} ${v.pattern ? `• Pattern: ${v.pattern}` : ''}</div>
            </div>
        `).join('')}
    </div>
    ` : `
    <div class="empty-state">
        <div class="empty-state-icon">✅</div>
        <h3>No Hygiene Violations Found!</h3>
        <p>Your code meets all hygiene standards. Keep up the great work!</p>
    </div>
    `}

    <div class="section">
        <h2 class="section-title">Performance Metrics</h2>
        <div class="performance-metrics">
            <div class="metrics-grid">
                <div class="metric">
                    <div class="metric-value">${report.analysisTime || 0}ms</div>
                    <div class="metric-label">Analysis Time</div>
                </div>
                <div class="metric">
                    <div class="metric-value">${report.cacheHitRate || 0}%</div>
                    <div class="metric-label">Cache Hit Rate</div>
                </div>
                <div class="metric">
                    <div class="metric-value">${report.memoryUsage || 0}MB</div>
                    <div class="metric-label">Memory Usage</div>
                </div>
                <div class="metric">
                    <div class="metric-value">${languages || 'None'}</div>
                    <div class="metric-label">Languages</div>
                </div>
            </div>
        </div>
    </div>

    <div class="actions">
        <button class="btn" onclick="analyzeWorkspace()">📁 Analyze Workspace</button>
        <button class="btn" onclick="analyzeFile()">📄 Analyze Current File</button>
        <button class="btn btn-secondary" onclick="clearDiagnostics()">🧹 Clear Diagnostics</button>
    </div>

    <script nonce="${nonce}">
        const vscode = acquireVsCodeApi();
        
        function analyzeWorkspace() {
            vscode.postMessage({ command: 'analyzeWorkspace' });
        }
        
        function analyzeFile() {
            vscode.postMessage({ command: 'analyzeFile' });
        }
        
        function clearDiagnostics() {
            vscode.postMessage({ command: 'clearDiagnostics' });
        }
    </script>
</body>
</html>`;
}

/**
 * Logging utilities
 */
function logInfo(message: string): void {
    if (outputChannel) {
        outputChannel.appendLine(`[INFO] ${new Date().toISOString()}: ${message}`);
    }
    console.log(`[Zeke] ${message}`);
}

function logError(message: string): void {
    if (outputChannel) {
        outputChannel.appendLine(`[ERROR] ${new Date().toISOString()}: ${message}`);
    }
    console.error(`[Zeke] ${message}`);
}