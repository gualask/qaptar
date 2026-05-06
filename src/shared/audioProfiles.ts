import type { AudioProfileId } from '@/types';

type SampleFormatLabel = 'PCM16' | 'Float32';

export type AudioProfileInfo = {
    id: AudioProfileId;
    label: string;
    description: string;
    spec: {
        sampleRateHz: number;
        channels: 1 | 2;
        sampleFormat: SampleFormatLabel;
    };
};

export const AUDIO_PROFILE_INFO: Record<AudioProfileId, AudioProfileInfo> = {
    speech: {
        id: 'speech',
        label: 'Speech',
        description: 'Optimized for speech recognition and small files.',
        spec: { sampleRateHz: 16_000, channels: 1, sampleFormat: 'PCM16' },
    },
    standard: {
        id: 'standard',
        label: 'Standard',
        description: 'Good quality and compatibility for general listening.',
        spec: { sampleRateHz: 48_000, channels: 2, sampleFormat: 'PCM16' },
    },
    studio: {
        id: 'studio',
        label: 'Studio',
        description: 'Best for editing and post-production (very large files).',
        spec: { sampleRateHz: 48_000, channels: 2, sampleFormat: 'Float32' },
    },
};

export const AUDIO_PROFILE_OPTIONS: readonly AudioProfileInfo[] = [
    AUDIO_PROFILE_INFO.speech,
    AUDIO_PROFILE_INFO.standard,
    AUDIO_PROFILE_INFO.studio,
];

export function formatProfileSpec(info: AudioProfileInfo): string {
    const rate = `${Math.round(info.spec.sampleRateHz / 1000)} kHz`;
    const channels = info.spec.channels === 1 ? 'Mono' : 'Stereo';
    return `${rate} · ${channels} · ${info.spec.sampleFormat}`;
}

export function approximateMbPerHour(info: AudioProfileInfo): number {
    const bytesPerSample = info.spec.sampleFormat === 'PCM16' ? 2 : 4;
    const bytesPerSecond = info.spec.sampleRateHz * info.spec.channels * bytesPerSample;
    const bytesPerHour = bytesPerSecond * 3600;
    const mbPerHour = bytesPerHour / (1024 * 1024);
    return Math.round(mbPerHour);
}
