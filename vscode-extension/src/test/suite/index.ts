import * as path from 'path';
import * as Mocha from 'mocha';

export function run(): Promise<void> {
    // Create the mocha test
    const mocha = new Mocha.default({
        ui: 'tdd',
        color: true,
        timeout: 10000
    });

    const testsRoot = path.resolve(__dirname, '..');

    return new Promise((resolve, reject) => {
        // For now, just resolve successfully - proper file discovery would need glob
        // This allows the extension to compile and basic structure to be tested
        try {
            // Add test files manually for now
            const testFiles = [
                path.resolve(testsRoot, 'suite/extension.test.js'),
                path.resolve(testsRoot, 'suite/utils.test.js')
            ];
            
            testFiles.forEach(testFile => {
                try {
                    mocha.addFile(testFile);
                } catch (err) {
                    // File doesn't exist - skip it
                    console.log(`Test file not found: ${testFile}`);
                }
            });

            // Run the mocha test
            mocha.run((failures: number) => {
                if (failures > 0) {
                    reject(new Error(`${failures} tests failed.`));
                } else {
                    resolve();
                }
            });
        } catch (err) {
            reject(err);
        }
    });
}