// npm drops symbolic links, which the Mac Catalyst framework needs, so the xcframework ships zipped as a Swift package.
const { execFileSync } = require('child_process');
const path = require('path');
const fs = require('fs-extra');

const rootDir = path.resolve(__dirname, '..', '..');
const source = path.join(rootDir, 'packages', 'nativescript-masonkit', 'platforms', 'ios');
const assets = path.join(rootDir, 'tools', 'assets', 'masonkit-ios');
const dist = path.join(rootDir, 'dist', 'packages', 'nativescript-masonkit');
const distIos = path.join(dist, 'platforms', 'ios');
const swiftPackage = path.join(distIos, 'Mason');

fs.removeSync(path.join(distIos, 'Mason.xcframework'));
fs.emptyDirSync(swiftPackage);
execFileSync('zip', ['-qryX', path.join(swiftPackage, 'Mason.xcframework.zip'), 'Mason.xcframework', '-x', '*.DS_Store'], { cwd: source, stdio: 'inherit' });
fs.copySync(path.join(assets, 'Package.swift'), path.join(swiftPackage, 'Package.swift'));
fs.copySync(path.join(assets, 'nativescript.config.ts'), path.join(dist, 'nativescript.config.ts'));
console.log('Packed Mason.xcframework as a Swift package.');
