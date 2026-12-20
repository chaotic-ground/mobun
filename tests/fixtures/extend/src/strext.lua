-- Adds to standard libraries, which Luau keeps read-only.
function string.shout(text)
  return string.upper(text) .. "!"
end
table.answer = 42
