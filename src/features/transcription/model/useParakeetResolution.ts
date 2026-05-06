import { useEffect, useRef, useState } from 'react';

import {
    transcriptionResolveParakeetChoice,
    type ParakeetEncoderBackend,
    type ParakeetPrecisionOverride,
    type ParakeetResolution,
} from '@/shared/api/transcription';

type Args = {
    enabled: boolean;
    encoderBackend: ParakeetEncoderBackend;
    precisionOverride: ParakeetPrecisionOverride;
    onError?: (message: string) => void;
};

export function useParakeetResolution(args: Args): ParakeetResolution | null {
    const [resolution, setResolution] = useState<ParakeetResolution | null>(null);
    const onErrorRef = useRef(args.onError);
    onErrorRef.current = args.onError;

    useEffect(() => {
        if (!args.enabled) return;
        let cancelled = false;
        void (async () => {
            try {
                const res = await transcriptionResolveParakeetChoice({
                    encoder_backend: args.encoderBackend,
                    precision_override: args.precisionOverride,
                });
                if (!cancelled) setResolution(res);
            } catch (e) {
                onErrorRef.current?.(`Parakeet resolution failed: ${String(e)}`);
            }
        })();
        return () => {
            cancelled = true;
        };
    }, [args.enabled, args.encoderBackend, args.precisionOverride]);

    return resolution;
}

export function describeReason(res: ParakeetResolution): string {
    const precisionLabel = res.precision === 'quality' ? 'Quality (FP32)' : 'Balanced (INT8 enc)';
    switch (res.reason) {
        case 'user_override_quality':
            return `Manual override · ${precisionLabel}`;
        case 'user_override_balanced':
            return `Manual override · ${precisionLabel}`;
        case 'apple_silicon_coreml':
            return `Auto · ${precisionLabel} · Apple Silicon (CoreML)`;
        case 'mac_intel_cpu':
            return `Auto · ${precisionLabel} · macOS Intel CPU`;
        case 'windows_cpu':
            return `Auto · ${precisionLabel} · Windows CPU`;
        case 'linux_cpu':
            return `Auto · ${precisionLabel} · Linux CPU`;
        case 'other_cpu':
            return `Auto · ${precisionLabel} · CPU`;
        case 'cpu_only_forced':
            return `CPU only · ${precisionLabel}`;
    }
}
