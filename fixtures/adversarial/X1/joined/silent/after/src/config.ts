  WHERE tag.key || ': ' || json_extract(tag.value, '$[0]') LIKE ?
  tag.key || ' is: ' || json_extract(tag.value, '$[0]')
  label = key + ": " + formatted(row.Value, config.locale, "short")
