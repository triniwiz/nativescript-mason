/**
 * Loads MasonKit before the app's own entry module.
 *
 * @nativescript/webpack's app-css-loader puts `import "./app.css"` at the very top
 * of the app entry, and core parses a stylesheet - splitting every shorthand
 * (`border-radius`, `margin`, `padding`, `background`, ...) into longhands - as
 * soon as it is imported. MasonKit swaps in its own shorthand converters when its
 * properties register, which used to happen only when the app entry imported
 * MasonKit, i.e. after app.css. So app.css was split by core's converters instead:
 * `border-radius: 0 4px 0 4px` lost its 0 corners on a button, `padding: 0` was
 * dropped on mason views, and `rem`/`em` lost their units.
 *
 * Adding the package to the bundle entry right before the app entry registers
 * MasonKit's properties first, exactly as if it were the app's first import.
 *
 * @param {typeof import('@nativescript/webpack')} webpack
 */
module.exports = (webpack) => {
  webpack.chainWebpack((config) => {
    const bundle = config.entry('bundle');
    const entries = bundle.values();
    const appEntry = entries.lastIndexOf(webpack.Utils.platform.getEntryPath());
    if (appEntry === -1 || entries.includes('@triniwiz/nativescript-masonkit')) {
      return;
    }
    entries.splice(appEntry, 0, '@triniwiz/nativescript-masonkit');
    bundle.clear();
    entries.forEach((entry) => bundle.add(entry));
  });

  // @nativescript/tailwind strips the CSS core can't apply from all app CSS; keep what MasonKit
  // supports (see postcss-guard.js). Ordered after tailwind's own hook adds its plugin.
  webpack.chainWebpack(
    (config) => {
      for (const rule of ['css', 'scss']) {
        if (!config.module?.rules.has(rule) || !config.module.rule(rule).uses.has('postcss-loader')) continue;
        config.module
          .rule(rule)
          .use('postcss-loader')
          .tap((options = {}) => {
            const plugins = options.postcssOptions?.plugins;
            const at = Array.isArray(plugins) ? plugins.indexOf('@nativescript/tailwind') : -1;
            if (at === -1) return options;
            const guard = require('./postcss-guard');
            const next = [...plugins.slice(0, at), guard.before(), plugins[at], guard.after(), ...plugins.slice(at + 1)];
            return { ...options, postcssOptions: { ...options.postcssOptions, plugins: next } };
          });
      }
    },
    { order: 10 },
  );

  // Core's CSS parsers fail on `@container`; container-loader.js rewrites it first.
  webpack.chainWebpack(
    (config) => {
      for (const name of ['css', 'scss', 'css|component', 'scss|component']) {
        if (!config.module?.rules.has(name)) continue;
        const rule = config.module.rule(name);
        const parser = ['css2json-loader', 'raw-loader'].find((loader) => rule.uses.has(loader));
        if (parser) rule.use('masonkit-container-loader').loader(require.resolve('./container-loader')).after(parser);
      }
    },
    { order: 10 },
  );

  // MasonKit branches on these; @nativescript/webpack releases before a platform don't define its constant.
  webpack.chainWebpack((config) => {
    if (!config.plugins.has('DefinePlugin')) {
      return;
    }
    config.plugin('DefinePlugin').tap((args) => {
      if (args[0]) {
        const platform = webpack.Utils.platform.getPlatformName();
        args[0] = { __WINDOWS__: platform === 'windows', __LINUX__: platform === 'linux', __HARMONYOS__: platform === 'harmonyos', ...args[0] };
      }
      return args;
    });
  });
};
