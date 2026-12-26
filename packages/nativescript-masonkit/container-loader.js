const { flattenContainerRules } = require('./container-rules');

/** Webpack loader: runs before the CSS is parsed. */
module.exports = function (source, map) {
  this.callback(null, flattenContainerRules(String(source)), map);
};
