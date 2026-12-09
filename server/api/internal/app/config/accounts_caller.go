package config

import (
	"fmt"
	"net/url"
	"strings"

	"github.com/reearth/reearthx/servicetoken"
)

// AccountsServiceCaller parses the client credentials Flow uses to call
// accounts with no user session. It returns nil when none of the four
// variables is set, and an error naming variables but never their values
// when only some are set or a value is unusable.
func (c *Config) AccountsServiceCaller() (*servicetoken.Config, error) {
	vars := []struct {
		name  string
		value string
	}{
		{"REEARTH_ACCOUNTS_API_AUDIENCE", c.AccountsApiAudience},
		{"REEARTH_ACCOUNTS_API_CLIENT_ID", c.AccountsApiClientID},
		{"REEARTH_ACCOUNTS_API_TOKEN_URL", c.AccountsApiTokenURL},
		{"REEARTH_ACCOUNTS_API_CLIENT_KEY", c.AccountsApiClientKey},
	}
	var missing []string
	for _, v := range vars {
		if v.value == "" {
			missing = append(missing, v.name)
		}
	}
	if len(missing) == len(vars) {
		return nil, nil
	}
	if len(missing) > 0 {
		return nil, fmt.Errorf("accounts service caller: set all four REEARTH_ACCOUNTS_API_* client variables or none; missing %s", strings.Join(missing, ", "))
	}

	if err := checkHTTPS("REEARTH_ACCOUNTS_API_TOKEN_URL", c.AccountsApiTokenURL, c.Dev); err != nil {
		return nil, err
	}
	if err := checkHTTPS("REEARTH_ACCOUNTS_API_HOST", c.AccountsApiHost, c.Dev); err != nil {
		return nil, err
	}
	key, err := servicetoken.ParsePrivateKeyPEM([]byte(c.AccountsApiClientKey))
	if err != nil {
		return nil, fmt.Errorf("accounts service caller: REEARTH_ACCOUNTS_API_CLIENT_KEY: %w", err)
	}
	return &servicetoken.Config{
		TokenURL: c.AccountsApiTokenURL,
		ClientID: c.AccountsApiClientID,
		Audience: c.AccountsApiAudience,
		Key:      key,
	}, nil
}

func checkHTTPS(name, raw string, dev bool) error {
	u, err := url.Parse(raw)
	if err == nil && u.Host != "" && (u.Scheme == "https" || (dev && u.Scheme == "http")) {
		return nil
	}
	return fmt.Errorf("accounts service caller: %s must be an absolute https URL (http is allowed only in dev)", name)
}
