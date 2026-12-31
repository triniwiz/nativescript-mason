import './core-host';
import { getViewById } from '@nativescript/core/ui/core/view-base';
import { configureMasonHost } from '@triniwiz/mason-core/host';

configureMasonHost({ getViewById });

export * from '@triniwiz/mason-core/forms';
