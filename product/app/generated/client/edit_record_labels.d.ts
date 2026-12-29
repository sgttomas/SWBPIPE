// Why: Verify the exact declaration by SHA-256 e92f029fe3df7040b3b9aea76195c2995d3c0870de71831687db7c658acb8ccd
declare namespace SWBPIPE {
  interface WindowCapabilities {
    readonly "edit_record_labels": {"description": "Edit a cap, instrument, olet or unclassified component's name, number, tags or notes, a primitive load's name, tags or notes, a case, combination or envelope number, or the project name.","layers": ["window","assistant"],"operation": {"action": "modify","records": {"cap": ["name","number","tags","notes"],"case": ["number"],"combination": ["number"],"distributed_load": ["name","tags","notes"],"envelope": ["number"],"imposed_motion": ["name","tags","notes"],"instrument": ["name","number","tags","notes"],"occasional_load": ["name","tags","notes"],"olet": ["name","number","tags","notes"],"point_load": ["name","tags","notes"],"project": ["name"],"seismic_load": ["name","tags","notes"],"temperature_load": ["name","tags","notes"],"unclassified": ["name","number","tags","notes"],"weight_load": ["name","tags","notes"],"wind_load": ["name","tags","notes"]}}};
  }
}
