local __mobun_next = next
local __mobun_getmetatable = getmetatable
local __mobun_type = type
local function __mobun_iterate(iterator, ...)
  if __mobun_type(iterator) ~= "table" then
    return iterator, ...
  end
  local metatable = __mobun_getmetatable(iterator)
  if __mobun_type(metatable) == "table" then
    if metatable.__iter then
      return metatable.__iter(iterator)
    end
    if metatable.__call then
      return iterator, ...
    end
  end
  return __mobun_next, iterator
end
