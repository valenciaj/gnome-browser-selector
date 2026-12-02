-- Pandoc filter for the PDF manuals:
-- * drops the "Read in English / Leer en español · PDF" line meant for GitHub,
-- * limits the height of screenshots that have no explicit size.
function Para(el)
  local text = pandoc.utils.stringify(el)
  if text:match("^Read in English") or text:match("^Leer en español") then
    return {}
  end
end

function Image(el)
  if not el.attributes.width and not el.attributes.height then
    el.attributes.height = "9cm"
  end
  return el
end

-- Long path-like inline code (URLs, patterns) may break at "/" and "."
-- instead of running into the margin or the next table column.
function Code(el)
  if FORMAT:match("latex") and #el.text >= 22 and el.text:match("^[%w%./:_%-%?=%*@]+$") then
    return pandoc.RawInline("latex", "{\\ttfamily\\nolinkurl{" .. el.text .. "}}")
  end
end
