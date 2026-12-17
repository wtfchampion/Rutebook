@echo off
setlocal
set "ROOT=%~dp0"

echo Cleaning generated build and cache folders in:
echo "%ROOT%"
echo.

call :remove "%ROOT%src-tauri\target"
call :remove "%ROOT%target"
call :remove "%ROOT%dist"
call :remove "%ROOT%ui\dist"
call :remove "%ROOT%.cache"
call :remove "%ROOT%ui\.cache"
call :remove "%ROOT%.vite"
call :remove "%ROOT%ui\.vite"

echo.
echo Cleanup finished.
pause
exit /b

:remove
if exist "%~1\" (
    echo Removing "%~1"
    rmdir /s /q "%~1"
    if exist "%~1\" (
        echo [FAILED] Could not remove "%~1"
    ) else (
        echo [OK] Removed
    )
)
exit /b
