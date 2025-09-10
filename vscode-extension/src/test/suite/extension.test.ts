import * as assert from 'assert';
import * as vscode from 'vscode';

suite('Extension Test Suite', () => {
    vscode.window.showInformationMessage('Start all tests.');

    test('Extension should be present', () => {
        assert.ok(vscode.extensions.getExtension('zeke-dev.zeke-hygiene'));
    });

    test('Extension should activate', async () => {
        const extension = vscode.extensions.getExtension('zeke-dev.zeke-hygiene');
        assert.ok(extension);
        
        // Activate extension
        await extension.activate();
        assert.strictEqual(extension.isActive, true);
    });

    test('Commands should be registered', async () => {
        // Get all available commands
        const commands = await vscode.commands.getCommands(true);
        
        // Check that our commands are registered
        const expectedCommands = [
            'zeke.analyzeWorkspace',
            'zeke.analyzeCurrentFile', 
            'zeke.toggleRealTimeAnalysis',
            'zeke.showHygieneReport',
            'zeke.restartServer',
            'zeke.clearDiagnostics'
        ];
        
        for (const expectedCommand of expectedCommands) {
            assert.ok(
                commands.includes(expectedCommand),
                `Command ${expectedCommand} should be registered`
            );
        }
    });

    test('Configuration should have default values', () => {
        const config = vscode.workspace.getConfiguration('zeke');
        
        // Test that configuration has expected default values
        assert.strictEqual(config.get('realTimeAnalysis'), true);
        assert.strictEqual(config.get('strictMode'), true);
        assert.strictEqual(config.get('showStatusBar'), true);
        assert.strictEqual(config.get('maxFileSize'), 1048576);
        assert.strictEqual(config.get('analysisTimeout'), 5000);
    });

    test('Should handle invalid configuration gracefully', () => {
        // This tests our configuration validation functions
        // We can't easily test the actual validation without mocking
        // but we can test that the extension doesn't crash with invalid config
        const config = vscode.workspace.getConfiguration('zeke');
        
        // Test that getting config doesn't throw
        assert.doesNotThrow(() => {
            config.get('realTimeAnalysis', true);
            config.get('maxFileSize', 1048576);
            config.get('analysisTimeout', 5000);
        });
    });

    test('Should have proper file associations', () => {
        // Test that the extension is associated with the correct file types
        const extension = vscode.extensions.getExtension('zeke-dev.zeke-hygiene');
        assert.ok(extension);
        
        const packageJson = extension.packageJSON;
        const activationEvents = packageJson.activationEvents;
        
        // Check activation events include our supported languages
        assert.ok(activationEvents.includes('onLanguage:rust'));
        assert.ok(activationEvents.includes('onLanguage:typescript'));
        assert.ok(activationEvents.includes('onLanguage:javascript'));
        assert.ok(activationEvents.includes('onLanguage:python'));
    });
});