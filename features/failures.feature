Feature: Know why a call failed
  As a script that must not crash on a store's answer
  I want a failure to come back as an error I can read, and a mistake in my call to fail loudly
  So that I can handle a refusal and fix a bug

  Scenario: A mock store accepts any text for a service and a user
    When this script runs:
      """
      local entry, err = keyring.mock():entry("", "")
      print(entry ~= nil, err)
      """
    Then it prints:
      """
      true	nil
      """

  Scenario Outline: A service, a user or a password that is not UTF-8 text is a mistake in the call
    When this script runs:
      """
      local store = keyring.mock()
      local entry = assert(store:entry("example.com", "ada"))
      local ok, err = pcall(function() <call> end)
      print(ok, string.find(tostring(err), "<place>: argument #<n> '<name>': expected UTF-8 text", 1, true) ~= nil)
      print((entry:get_password()))
      """
    Then it prints:
      """
      false	true
      nil
      """

    Examples:
      | call                                 | place                      | n | name     |
      | store:entry("\\255", "ada")          | keyring.Store:entry        | 1 | service  |
      | store:entry("example.com", "\\255")  | keyring.Store:entry        | 2 | user     |
      | entry:set_password("\\255")          | keyring.Entry:set_password | 1 | password |

  Scenario Outline: A value that is not what a function takes is a mistake in the call
    When this script runs:
      """
      local ok, err = pcall(function() <call> end)
      print(ok, err ~= nil)
      """
    Then it prints:
      """
      false	true
      """

    Examples:
      | call                                                  |
      | keyring.mock():entry(1, "ada")                        |
      | keyring.mock():entry("example.com")                   |
      | assert(keyring.mock():entry("a", "b")):set_secret(1)  |
      | assert(keyring.mock():entry("a", "b")):set_password() |

  Scenario: Every error says its kind and its message
    When this script runs:
      """
      local entry = assert(keyring.mock():entry("example.com", "key"))
      assert(entry:set_secret("\255"))
      local _, err = entry:get_password()
      print(err.kind, err.op, type(err.message))
      """
    Then it prints:
      """
      bad_encoding	keyring.Entry:get_password	string
      """
