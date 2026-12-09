Feature: Find the credentials a store holds
  As a script that does not know every credential's name
  I want to list the entries that match a description
  So that I can read or delete them without naming each

  Scenario: With no description every credential is found
    When this script runs:
      """
      local store = keyring.mock()
      assert(assert(store:entry("example.com", "ada")):set_password("a"))
      assert(assert(store:entry("example.com", "grace")):set_password("g"))
      assert(assert(store:entry("other.org", "ada")):set_password("o"))
      print(#assert(store:search()), #assert(store:search({})))
      """
    Then it prints:
      """
      3	3
      """

  Scenario: A mock store matches service and user as substrings
    When this script runs:
      """
      local store = keyring.mock()
      assert(assert(store:entry("example.com", "ada")):set_password("a"))
      assert(assert(store:entry("example.com", "grace")):set_password("g"))
      assert(assert(store:entry("other.org", "ada")):set_password("o"))
      local found = assert(store:search({ service = "example", user = "ada" }))
      print(#found, found[1]:get_specifiers())
      print((found[1]:get_password()))
      print(#assert(store:search({ user = "ada" })), #assert(store:search({ service = "nowhere" })))
      """
    Then it prints:
      """
      1	example.com	ada
      a
      2	0
      """

  Scenario: An entry from a search can be changed and deleted
    When this script runs:
      """
      local store = keyring.mock()
      assert(assert(store:entry("example.com", "ada")):set_password("old"))
      local found = assert(store:search({ user = "ada" }))
      assert(found[1]:set_password("new"))
      print((assert(store:entry("example.com", "ada")):get_password()))
      print(found[1]:delete_credential())
      print((assert(store:entry("example.com", "ada")):get_password()))
      """
    Then it prints:
      """
      new
      true	nil
      nil
      """

  Scenario: Something other than text in a description is refused before the store
    When this script runs:
      """
      local store = keyring.mock()
      local ok, err = pcall(store.search, store, { service = 1 })
      print(ok, string.find(tostring(err), "keyring.Store:search: argument #1 'spec'", 1, true) ~= nil)
      """
    Then it prints:
      """
      false	true
      """
