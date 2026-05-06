import {
    AUDIO_PROFILE_INFO,
    AUDIO_PROFILE_OPTIONS,
    approximateMbPerHour,
    formatProfileSpec,
} from '@/shared/audioProfiles';
import { DropdownSelect } from '@/shared/ui/DropdownSelect';
import { Section } from '@/shared/ui/Section';
import type { AudioProfileId } from '@/types';

export function ProfileRow(props: {
    profile: AudioProfileId;
    onChangeProfile: (next: AudioProfileId) => void;
}) {
    const info = AUDIO_PROFILE_INFO[props.profile];

    return (
        <Section title="Profile">
            <DropdownSelect
                items={AUDIO_PROFILE_OPTIONS.map((opt) => ({
                    id: opt.id,
                    label: opt.label,
                    searchText: `${opt.id} ${opt.label}`,
                }))}
                valueId={props.profile}
                onChange={(next) => props.onChangeProfile(next as AudioProfileId)}
                searchable={false}
            />
            <div className="text-xs text-slate-300 space-y-1">
                <div>{info.description}</div>
                <div className="text-slate-400">
                    {formatProfileSpec(info)} — ~{approximateMbPerHour(info)} MB/hour
                </div>
            </div>
        </Section>
    );
}
