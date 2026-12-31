// Why: Verify the exact declaration by SHA-256 ff17e41aa0a9583a6d1153fcaef2db7e17cfac62eabf84b6c4864d717f29cf9b
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "edit_wind_input": {"description": "Change or clear selected wind profile or level fields without changing its identity.","layers": ["window","assistant"],"operation": {"action": "modify","records": {"wind_level": ["name","tags","notes","profile","elevation","pressure","speed"],"wind_profile": ["name","tags","notes","datum_elevation","reference_density","drag_coefficient"]}}};
  }
}
