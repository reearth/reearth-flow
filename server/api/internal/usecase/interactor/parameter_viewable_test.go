package interactor

import (
	"context"
	"errors"
	"testing"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	accountsuser "github.com/reearth/reearth-accounts/server/pkg/user"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/memory"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/parameter"
	"github.com/reearth/reearth-flow/api/pkg/project"
	"github.com/reearth/reearthx/rerror"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

type viewableParamsFixture struct {
	uc                     *Parameter
	member, outsider, anon context.Context
	public, private        *project.Project
	archived, empty        *project.Project
}

// setupViewableParams saves, in one workspace, a public, a private and an
// archived public project, each with a private variable at index 0 and a
// public one at index 1 (saved in reverse, so order comes from the index), and
// a public project with no variables.
func setupViewableParams(t *testing.T) viewableParamsFixture {
	t.Helper()
	ws := accountsid.NewWorkspaceID()
	projects := memory.NewProject()
	params := memory.NewParameter()

	newCtx := func(name string) context.Context {
		u := accountsuser.New().NewID().Name(name).Email(name + "@example.com").MustBuild()
		return adapter.AttachUser(context.Background(), u)
	}
	member, outsider := newCtx("member"), newCtx("outsider")
	memberID := adapter.User(member).ID()
	checker := permissionFunc(func(ctx context.Context, wids ...accountsid.WorkspaceID) bool {
		u := adapter.User(ctx)
		return u != nil && u.ID() == memberID && len(wids) == 1 && wids[0] == ws
	})

	f := viewableParamsFixture{
		uc:       &Parameter{paramRepo: params, projectRepo: projects, permissionChecker: checker},
		member:   member,
		outsider: outsider,
		anon:     context.Background(),
	}
	save := func(v project.Visibility, archived, withVars bool) *project.Project {
		p := project.New().NewID().Workspace(ws).Name("p").Visibility(v).IsArchived(archived).MustBuild()
		require.NoError(t, projects.Save(context.Background(), p))
		if !withVars {
			return p
		}
		pub, err := parameter.New().ProjectID(p.ID()).Name("public").Type(parameter.TypeText).
			Public(true).DefaultValue("visible").Index(1).Build()
		require.NoError(t, err)
		priv, err := parameter.New().ProjectID(p.ID()).Name("private").Type(parameter.TypeChoice).
			Public(false).Required(true).DefaultValue("secret").
			Config(map[string]any{"choices": []any{"secret", "other"}}).Index(0).Build()
		require.NoError(t, err)
		require.NoError(t, params.Save(context.Background(), pub))
		require.NoError(t, params.Save(context.Background(), priv))
		return p
	}
	f.public = save(project.VisibilityPublic, false, true)
	f.private = save(project.VisibilityPrivate, false, true)
	f.archived = save(project.VisibilityPublic, true, true)
	f.empty = save(project.VisibilityPublic, false, false)
	return f
}

// permissionFunc grants what allow says yes to, for any resource and action.
type permissionFunc func(ctx context.Context, wids ...accountsid.WorkspaceID) bool

var _ gateway.PermissionChecker = permissionFunc(nil)

func (f permissionFunc) CheckPermission(ctx context.Context, _, _ string, wids ...accountsid.WorkspaceID) (bool, error) {
	return f(ctx, wids...), nil
}

// namedValue is a returned variable's name and value.
type namedValue struct {
	value any
	name  string
}

func valuesOf(l *parameter.ParameterList) []namedValue {
	var out []namedValue
	for _, p := range *l {
		out = append(out, namedValue{name: p.Name(), value: p.DefaultValue()})
	}
	return out
}

func TestParameter_FetchViewableByProject(t *testing.T) {
	f := setupViewableParams(t)
	withheld := []namedValue{{name: "private", value: nil}, {name: "public", value: "visible"}}
	all := []namedValue{{name: "private", value: "secret"}, {name: "public", value: "visible"}}

	tests := []struct {
		ctx     context.Context
		wantErr error
		project *project.Project
		name    string
		want    []namedValue
	}{
		{name: "public project, member: private value withheld", ctx: f.member, project: f.public, want: withheld},
		{name: "public project, outsider: private value withheld", ctx: f.outsider, project: f.public, want: withheld},
		{name: "public project, no user: private value withheld", ctx: f.anon, project: f.public, want: withheld},
		{name: "private project, member: every value", ctx: f.member, project: f.private, want: all},
		{name: "private project, outsider: hidden", ctx: f.outsider, project: f.private, wantErr: rerror.ErrNotFound},
		{name: "private project, no user: hidden", ctx: f.anon, project: f.private, wantErr: rerror.ErrNotFound},
		{name: "archived public project, member: still withheld", ctx: f.member, project: f.archived, want: withheld},
		{name: "archived public project, outsider: hidden", ctx: f.outsider, project: f.archived, wantErr: rerror.ErrNotFound},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			got, err := f.uc.FetchViewableByProject(tt.ctx, tt.project.ID())
			if tt.wantErr != nil {
				assert.ErrorIs(t, err, tt.wantErr)
				return
			}
			require.NoError(t, err)
			assert.Equal(t, tt.want, valuesOf(got))
		})
	}

	t.Run("a withheld variable keeps its definition", func(t *testing.T) {
		got, err := f.uc.FetchViewableByProject(f.outsider, f.public.ID())
		require.NoError(t, err)
		priv := (*got)[0]
		assert.Equal(t, parameter.TypeChoice, priv.Type())
		assert.True(t, priv.Required())
		assert.False(t, priv.Public())
		assert.Equal(t, map[string]any{"choices": []any{"secret", "other"}}, priv.Config())
		assert.Nil(t, priv.DefaultValue())
	})

	t.Run("the stored variable keeps its value", func(t *testing.T) {
		_, err := f.uc.FetchViewableByProject(f.outsider, f.public.ID())
		require.NoError(t, err)
		stored, err := f.uc.paramRepo.FindByProject(context.Background(), f.public.ID())
		require.NoError(t, err)
		for _, p := range *stored {
			assert.NotNil(t, p.DefaultValue(), p.Name())
		}
	})

	t.Run("no variables is an empty list", func(t *testing.T) {
		got, err := f.uc.FetchViewableByProject(f.outsider, f.empty.ID())
		require.NoError(t, err)
		require.NotNil(t, got)
		assert.Zero(t, got.Len())
	})

	t.Run("unknown project", func(t *testing.T) {
		_, err := f.uc.FetchViewableByProject(f.member, id.NewProjectID())
		assert.True(t, errors.Is(err, rerror.ErrNotFound), err)
	})
}
