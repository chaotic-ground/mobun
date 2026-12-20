local M = { version = "1.2", calls = 0 }
function M.upper(text)
  M.calls = M.calls + 1
  return string.upper(text)
end
return M
