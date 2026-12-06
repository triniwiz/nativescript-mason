import { InputElementBase } from './common';
export class Input extends InputElementBase {
  value: string;
  checked: boolean;
  valueAsNumber: number;
  valueAsDate: Date | null;
  /**
   * Windows and Xbox: as on the web, a negative value keeps the input out of keyboard and gamepad
   * focus (on Xbox, a focused text box opens the on-screen keyboard on A). Ignored on other
   * platforms.
   */
  tabIndex: number;
}
