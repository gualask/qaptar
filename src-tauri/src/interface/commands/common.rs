pub fn parse_profile(profile: &str) -> Result<crate::domain::AudioProfile, String> {
    profile
        .parse::<crate::domain::AudioProfile>()
        .map_err(|e| e.to_string())
}
