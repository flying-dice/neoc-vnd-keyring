Feature: Keep a password in a credential store
  As a script that holds a secret for a service and a user
  I want to store it, read it back, replace it and delete it
  So that the secret lives in a credential store and not in a file of mine

  Scenario: A password is kept, replaced and deleted
    When this script runs:
      """
      local entry = assert(keyring.mock():entry("example.com", "ada"))
      print(entry:set_password("first"))
      print((entry:get_password()))
      print(entry:set_password("second"))
      print((entry:get_password()))
      print(entry:delete_credential())
      print((entry:get_password()))
      """
    Then it prints:
      """
      true	nil
      first
      true	nil
      second
      true	nil
      nil
      """

  Scenario: A credential that is not there is an answer and not an error
    When this script runs:
      """
      local entry = assert(keyring.mock():entry("example.com", "nobody"))
      print(entry:get_password())
      print(entry:get_secret())
      print(entry:delete_credential())
      """
    Then it prints:
      """
      nil	nil
      nil	nil
      false	nil
      """

  Scenario: Two entries with one name are one credential
    When this script runs:
      """
      local store = keyring.mock()
      assert(assert(store:entry("example.com", "ada")):set_password("shared"))
      print((assert(store:entry("example.com", "ada")):get_password()))
      """
    Then it prints:
      """
      shared
      """

  Scenario: A mock store is its own, and holds nothing another holds
    When this script runs:
      """
      local one, other = keyring.mock(), keyring.mock()
      assert(assert(one:entry("example.com", "ada")):set_password("mine"))
      print((assert(other:entry("example.com", "ada")):get_password()))
      """
    Then it prints:
      """
      nil
      """

  Scenario: An entry says the service and user it was made from
    When this script runs:
      """
      local entry = assert(keyring.mock():entry("example.com", "ada"))
      print(entry:get_specifiers())
      """
    Then it prints:
      """
      example.com	ada
      """

  Scenario: Text of any script is a password, whatever its characters
    When this script runs:
      """
      local entry = assert(keyring.mock():entry("例え.jp", "Zoë"))
      assert(entry:set_password("pässwörd ✓"))
      print((entry:get_password()))
      """
    Then it prints:
      """
      pässwörd ✓
      """
