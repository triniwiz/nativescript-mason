import { join } from 'path';

// Absolute, because CLIs before 9.1 resolve relative paths against the app.
const SPMPackages = [{ name: 'Mason', libs: ['Mason'], path: join(__dirname, 'platforms/ios/Mason') }];

export default { ios: { SPMPackages }, visionos: { SPMPackages } };
