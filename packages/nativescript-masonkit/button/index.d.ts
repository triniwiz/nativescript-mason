import { ButtonBase } from '../common';

export class Button extends ButtonBase {
  /**
   * Windows and Xbox: as on the web, a negative value keeps the button out of keyboard and gamepad
   * focus, for games that read the controller themselves. Ignored on other platforms.
   */
  tabIndex: number;
}
