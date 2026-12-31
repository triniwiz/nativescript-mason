import './core-host';
import { colorProperty } from '@nativescript/core/ui/styling/style-properties';
import { configureMasonHost } from '@triniwiz/mason-core/host';

configureMasonHost({ colorSourceKey: colorProperty.sourceKey });

export * from '@triniwiz/mason-core/computed-style';
